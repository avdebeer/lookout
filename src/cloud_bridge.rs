//! One private loopback window per selected message/draft. The capability lives in
//! the URL fragment until JS takes it, and is never part of an HTTP request URL.
use super::*;
use anyhow::{Context as _, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures::{
    StreamExt,
    channel::{mpsc, oneshot},
};
use serde_json::{Value as V, json};
use std::{
    io::Read,
    sync::{Mutex, RwLock},
    time::{Duration, Instant},
};
use tiny_http::{Request, Response};
use url::Url;

const MAX: usize = 128 * 1024 * 1024;
const IDLE: Duration = Duration::from_secs(1800);
type Action = (String, Vec<u8>, oneshot::Sender<bool>);
type Book = Vec<nimbra_core::system_contacts::Match>;
include!("lookout_profiles.rs");
static CONTACTS: RwLock<Option<(String, String, Book)>> = RwLock::new(None);
pub(super) fn matches(q: &str, space: &str) -> Book {
    let q = q.to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    CONTACTS
        .read()
        .unwrap()
        .as_ref()
        .filter(|(s, _, _)| s == space)
        .into_iter()
        .flat_map(|(_, _, b)| b.iter())
        .filter(|m| {
            m.person.address.to_lowercase().contains(&q)
                || m.person.name.to_lowercase().contains(&q)
        })
        .take(32)
        .cloned()
        .collect()
}
struct WindowData {
    meta: V,
    client: Option<Arc<mail::Client>>,
    attachments: Vec<mail::Attachment>,
    local: Vec<std::path::PathBuf>,
    tx: mpsc::UnboundedSender<Action>,
    pending: Option<(Url, String, String)>,
    bound: Option<Session>,
    login_space: String,
}
#[derive(Clone)]
struct Session {
    base: Url,
    auth: String,
    uid: String,
    id: String,
    space: String,
}

type Reply = (u16, Vec<u8>);
fn ok(value: V) -> Result<Reply> {
    Ok((200, serde_json::to_vec(&value)?))
}
fn field<'a>(v: &'a V, k: &str) -> Result<&'a str> {
    v[k].as_str().context("Missing parameter")
}
fn header<'a>(r: &'a Request, k: &'static str) -> &'a str {
    r.headers()
        .iter()
        .find(|h| h.field.equiv(k))
        .map(|h| h.value.as_str())
        .unwrap_or("")
}
fn remote(method: &str, url: &str, headers: &[(&str, &str)], bytes: &[u8]) -> Result<Reply> {
    let agent = crate::http::agent(
        crate::http::settings()
            .max_redirects(0)
            .allow_non_standard_methods(true)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(150)))
            .build(),
    );
    let mut b = ureq::http::Request::builder()
        .uri(url)
        .method(method)
        .header("User-Agent", "Lookout Mail/1.1");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let mut res = agent.run(b.body(bytes)?).map_err(|_| {
        anyhow::anyhow!("Connection failed. Check the address, TLS and service availability.")
    })?;
    let code = res.status().as_u16();
    let data = res
        .body_mut()
        .with_config()
        .limit(MAX as u64)
        .read_to_vec()?;
    Ok((code, data))
}
fn require_json((code, data): Reply) -> Result<V> {
    ensure!((200..300).contains(&code), "Service returned HTTP {code}");
    Ok(serde_json::from_slice(&data)?)
}
fn dav_path(path: &str, method: &str) -> bool {
    let p = path.split('?').next().unwrap_or("");
    if p.contains(['#', '\\']) || p.split('/').any(|s| matches!(s, "." | "..")) {
        return false;
    }
    let lower = p.to_ascii_lowercase();
    if ["%2e", "%2f", "%5c", "%00"]
        .iter()
        .any(|s| lower.contains(s))
    {
        return false;
    }
    if [
        "remote.php/dav/files/",
        "remote.php/dav/addressbooks/",
        "remote.php/dav/calendars/",
    ]
    .iter()
    .any(|v| p.starts_with(v))
    {
        return matches!(method, "PROPFIND" | "REPORT" | "GET" | "PUT" | "MKCOL");
    }
    if p == "ocs/v2.php/cloud/user" {
        return method == "GET";
    }
    if method == "DELETE" {
        return p
            .strip_prefix("ocs/v2.php/apps/files_sharing/api/v1/shares/")
            .is_some_and(|x| x.parse::<u64>().is_ok());
    }
    matches!(method, "GET" | "POST" | "PUT")
        && [
            "ocs/v2.php/apps/files_sharing/api/v1/shares",
            "ocs/v2.php/apps/spreed/api/v4/room",
            "ocs/v2.php/apps/spreed/api/v1/chat/",
            "ocs/v2.php/taskprocessing/",
            "index.php/apps/deck/api/v1.0/boards",
        ]
        .iter()
        .any(|v| p.starts_with(v))
}
impl WindowData {
    fn source(&self, i: usize) -> Result<Vec<u8>> {
        if !self.local.is_empty() {
            let p = self.local.get(i).context("Unknown file")?;
            let file = std::fs::File::open(p)?;
            ensure!(file.metadata()?.is_file(), "Choose a regular file");
            let mut v = vec![];
            file.take(MAX as u64 + 1).read_to_end(&mut v)?;
            ensure!(v.len() <= MAX, "File exceeds 128 MiB");
            return Ok(v);
        }
        let c = self.client.as_deref().context("Reopen this email online")?;
        if i == 0 {
            return reading::download_found(
                c,
                field(&self.meta, "key")?,
                field(&self.meta, "mid")?,
                mail::ORIGINAL,
            );
        }
        reading::attachment_bytes(
            Some(c),
            self.attachments.get(i - 1).context("Unknown attachment")?,
        )
    }
    fn api(&mut self, r: &mut Request) -> Result<Reply> {
        let mut buf = vec![];
        ensure!(
            r.body_length().is_some_and(|n| n <= MAX),
            "Request exceeds 128 MiB"
        );
        r.as_reader().take(MAX as u64 + 1).read_to_end(&mut buf)?;
        ensure!(buf.len() <= MAX, "Request too large");
        let route = r.url();
        let input = || serde_json::from_slice::<V>(&buf);
        match route {
            "/context" => {
                let mut v = self.meta.clone();
                v.as_object_mut().unwrap().remove("key");
                v["default"] = json!(std::env::var("LOOKOUT_NEXTCLOUD_URL").unwrap_or_default());
                v["providers"] = json!(providers());
                v["registry"] = self.profiles()?;
                if !self.management()
                    && let Some(p) = v["registry"]["profiles"].as_array().and_then(|a| {
                        a.iter()
                            .find(|p| self.bound.as_ref().is_some_and(|b| p["id"] == b.id))
                            .or_else(|| a.first())
                    })
                {
                    let id = field(p, "id")?.to_owned();
                    if let Ok(account) = self.bind(&id) {
                        v["uid"] = account["uid"].clone();
                        v["base"] = account["base"].clone();
                        v["id"] = account["id"].clone();
                    }
                }
                return ok(v);
            }
            "/start" => {
                let v = input()?;
                let base = crate::nextcloud::server(field(&v, "base")?)
                    .context("Enter an HTTPS Nextcloud address")?;
                self.login_space = v["space"].as_str().unwrap_or(self.space()).to_string();
                ensure!(
                    self.valid_space(&self.login_space)
                        && (self.meta["manage"] == "accounts" || self.login_space == self.space()),
                    "Invalid Space"
                );
                let spec = require_json(remote(
                    "POST",
                    base.join("index.php/login/v2")?.as_str(),
                    &[("Accept", "application/json")],
                    &[],
                )?)?;
                let poll = Url::parse(field(&spec["poll"], "endpoint")?)?;
                let login = Url::parse(field(&spec, "login")?)?;
                ensure!(
                    poll.origin() == base.origin()
                        && login.origin() == base.origin()
                        && poll.path().starts_with(base.path()),
                    "Nextcloud returned a different origin"
                );
                self.pending = Some((base, poll.into(), field(&spec["poll"], "token")?.into()));
                return ok(json!({"login":login.as_str()}));
            }
            "/poll" => {
                let (base, poll, token) = self.pending.as_ref().context("Start login again")?;
                let form = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("token", token)
                    .finish();
                let response = remote(
                    "POST",
                    poll,
                    &[("Content-Type", "application/x-www-form-urlencoded")],
                    form.as_bytes(),
                )?;
                if response.0 == 404 {
                    return ok(json!({"waiting":true}));
                }
                let v = require_json(response)?;
                ensure!(
                    crate::nextcloud::server(field(&v, "server")?).as_ref() == Some(base),
                    "Server path differs from the configured address"
                );
                let auth = format!(
                    "Basic {}",
                    STANDARD.encode(format!(
                        "{}:{}",
                        field(&v, "loginName")?,
                        field(&v, "appPassword")?
                    ))
                );
                let profile = require_json(remote(
                    "GET",
                    base.join("ocs/v2.php/cloud/user?format=json")?.as_str(),
                    &[
                        ("Authorization", &auth),
                        ("OCS-APIRequest", "true"),
                        ("Accept", "application/json"),
                    ],
                    &[],
                )?)?;
                let uid = field(&profile["ocs"]["data"], "id")?.to_owned();
                let id = format!("c10d{}", mail::new_account_id()?);
                let space = self.login_space.clone();
                let profile = Profile {
                    id: id.clone(),
                    space: space.clone(),
                    base: base.to_string(),
                    uid: uid.clone(),
                };
                crate::servers::store_password(
                    &id,
                    &json!({"uid":uid,"base":base.as_str(),"auth":auth}).to_string(),
                )?;
                if let Err(e) = change(|d| {
                    ensure!(
                        !d.profiles
                            .iter()
                            .any(|p| p.base == profile.base && p.uid == uid),
                        "Already connected. Select the existing account."
                    );
                    d.profiles.push(profile);
                    Ok(())
                }) {
                    crate::servers::forget_password(&id);
                    return Err(e);
                }
                self.bound = Some(Session {
                    id: id.clone(),
                    space,
                    uid: uid.clone(),
                    base: base.clone(),
                    auth,
                });
                let result =
                    ok(json!({"uid":uid,"base":base.as_str(),"id":id,"registry":self.profiles()?}));
                self.pending = None;
                return result;
            }
            "/source" => {
                let bytes =
                    self.source(input()?["index"].as_u64().context("Choose a file")? as usize)?;
                ensure!(bytes.len() <= MAX, "File exceeds 128 MiB");
                return Ok((200, bytes));
            }
            "/draft" => {
                let what = header(r, "X-Action");
                ensure!(
                    matches!(what, "text" | "file" | "to" | "ordinary"),
                    "Invalid action"
                );
                let name = url::form_urlencoded::parse(header(r, "X-Name").as_bytes())
                    .next()
                    .map(|(k, _)| k.to_string())
                    .unwrap_or_default();
                let (tx, rx) = oneshot::channel();
                self.tx
                    .unbounded_send((format!("{what}:{name}"), buf, tx))
                    .map_err(|_| anyhow::anyhow!("Window closed"))?;
                ensure!(
                    futures::executor::block_on(rx).unwrap_or(false),
                    "Draft unavailable or attachment limit exceeded"
                );
                return ok(json!(true));
            }
            "/ai" => return ai(input()?),
            "/billing" => return billing(input()?),
            _ => {}
        }
        match route {
            "/select" => return ok(self.bind(field(&input()?, "id")?)?),
            "/labels" => return self.label_update(input()?),
            "/move" if self.meta["manage"] == "accounts" => {
                let v = input()?;
                let id = field(&v, "id")?;
                let space = field(&v, "space")?;
                ensure!(self.valid_space(space), "Invalid Space");
                change(|d| {
                    d.profiles
                        .iter_mut()
                        .find(|p| p.id == id)
                        .context("Account removed")?
                        .space = space.into();
                    Ok(())
                })?;
                *CONTACTS.write().unwrap() = None;
                self.bound = None;
                return ok(self.profiles()?);
            }
            _ => {}
        }
        let s = self.bound.clone().context("Choose a Nextcloud account")?;
        ensure!(
            data(|d| d.profiles.iter().any(|p| p.id == s.id
                && p.space == s.space
                && p.uid == s.uid
                && p.base == s.base.as_str()))?,
            "Account changed. Reopen this workspace."
        );
        match route {
            "/logout" => {
                let code = remote(
                    "DELETE",
                    s.base.join("ocs/v2.php/core/apppassword")?.as_str(),
                    &[("Authorization", &s.auth), ("OCS-APIRequest", "true")],
                    &[],
                )
                .map(|r| r.0)
                .unwrap_or(0);
                change(|d| {
                    d.profiles.retain(|p| p.id != s.id);
                    Ok(())
                })?;
                crate::servers::forget_password(&s.id);
                self.bound = None;
                *CONTACTS.write().unwrap() = None;
                return ok(json!({"revoked":(200..300).contains(&code)}));
            }
            "/contacts" => {
                let rows = input()?;
                let mut book = vec![];
                for row in rows
                    .as_array()
                    .context("Expected contacts")?
                    .iter()
                    .take(20000)
                {
                    let email = field(row, "email")?;
                    if email.contains('@')
                        && !email.contains([',', ';', '\n', '\r', '<', '>', ' '])
                        && email.len() <= 320
                    {
                        book.push(nimbra_core::system_contacts::Match {
                            person: mail::Person {
                                name: field(row, "name")?.chars().take(200).collect(),
                                address: email.into(),
                            },
                            organization: String::new(),
                            score: 1.0,
                        });
                    }
                }
                *CONTACTS.write().unwrap() = Some((s.space, s.id, book));
                return ok(json!(true));
            }
            "/cloud" => {
                let method = header(r, "X-Method");
                let path = header(r, "X-Path");
                ensure!(dav_path(path, method), "Unsupported Nextcloud operation");
                let url = s.base.join(path)?;
                ensure!(
                    url.origin() == s.base.origin() && url.path().starts_with(s.base.path()),
                    "Invalid path"
                );
                let mut headers = vec![
                    ("Authorization", s.auth.as_str()),
                    ("OCS-APIRequest", "true"),
                    ("Accept", "application/json"),
                ];
                for (a, b) in [
                    ("X-Type", "Content-Type"),
                    ("X-Depth", "Depth"),
                    ("X-Match", "If-Match"),
                    ("X-None", "If-None-Match"),
                ] {
                    let v = header(r, a);
                    if !v.is_empty() {
                        headers.push((b, v))
                    }
                }
                return remote(method, url.as_str(), &headers, &buf);
            }
            _ => anyhow::bail!("Unknown operation"),
        }
    }
}

const MODELS: [(&str, &str); 8] = [
    ("Ollama", "http://127.0.0.1:11434/v1/chat/completions"),
    ("LocalAI", "http://127.0.0.1:8080/v1/chat/completions"),
    ("OpenAI", "https://api.openai.com/v1/chat/completions"),
    (
        "Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
    ),
    ("Claude", "https://api.anthropic.com/v1/messages"),
    ("Mistral", "https://api.mistral.ai/v1/chat/completions"),
    ("Groq", "https://api.groq.com/openai/v1/chat/completions"),
    (
        "NVIDIA",
        "https://integrate.api.nvidia.com/v1/chat/completions",
    ),
];
fn var(key: &str) -> String {
    std::env::var(format!("LOOKOUT_{key}")).unwrap_or_default()
}
fn providers() -> Vec<&'static str> {
    let allowed = var("AI_ALLOW");
    MODELS
        .iter()
        .filter(|(name, _)| {
            matches!(*name, "Ollama" | "LocalAI")
                || allowed.split(',').any(|s| {
                    s.trim().eq_ignore_ascii_case(name)
                        && !var(&format!("{}_KEY", name.to_uppercase())).is_empty()
                })
        })
        .map(|x| x.0)
        .collect()
}
fn ai(v: V) -> Result<Reply> {
    let name = field(&v, "provider")?;
    ensure!(providers().contains(&name), "This provider is disabled");
    let endpoint = MODELS.iter().find(|pair| pair.0 == name).unwrap().1;
    let prompt = field(&v, "prompt")?;
    let model = field(&v, "model")?.trim();
    ensure!(
        !model.is_empty() && model.len() < 200 && prompt.len() <= 100000,
        "Specify a model and use less than 100 KB of text"
    );
    let key = var(&format!("{}_KEY", name.to_uppercase()));
    let auth = format!("Bearer {key}");
    let mut h = vec![("Content-Type", "application/json")];
    let mut body =
        json!({"model":model,"messages":[{"role":"user","content":prompt}],"stream":false});
    if name == "Claude" {
        h.extend([
            ("x-api-key", key.as_str()),
            ("anthropic-version", "2023-06-01"),
        ]);
        body["max_tokens"] = json!(3000)
    } else if !key.is_empty() {
        h.push(("Authorization", &auth))
    }
    let res = require_json(remote("POST", endpoint, &h, &serde_json::to_vec(&body)?)?)?;
    let result = if name == "Claude" {
        &res["content"][0]["text"]
    } else {
        &res["choices"][0]["message"]["content"]
    };
    ok(json!({"text":result.as_str().context("No text in provider response")?}))
}
fn billing(v: V) -> Result<Reply> {
    let base =
        crate::nextcloud::server(&var("FOSSBILLING_URL")).context("Set LOOKOUT_FOSSBILLING_URL")?;
    let key = var("FOSSBILLING_KEY");
    ensure!(!key.is_empty(), "Missing billing key");
    let email = field(&v, "email")?.trim();
    ensure!(
        email.contains('@') && email.len() < 321,
        "Enter a customer email"
    );
    let auth = format!("Basic {}", STANDARD.encode(format!("admin:{key}")));
    let form = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("email", email)
        .append_pair("search", email)
        .finish();
    let result = require_json(remote(
        "POST",
        base.join("api/admin/client/get_list")?.as_str(),
        &[
            ("Authorization", &auth),
            ("Content-Type", "application/x-www-form-urlencoded"),
        ],
        form.as_bytes(),
    )?)?;
    let clients = result["result"]["list"]
        .as_array()
        .context("Billing lookup failed")?;
    let found = clients
        .iter()
        .find(|v| {
            v["email"]
                .as_str()
                .is_some_and(|e| e.eq_ignore_ascii_case(email))
        })
        .context("No exact customer match")?;
    ok(json!({"id":found["id"],"email":email}))
}
fn serve(listener: tiny_http::Server, mut state: WindowData, secret: String, host: String) {
    let origin = format!("http://{host}");
    let mut last = Instant::now();
    while last.elapsed() < IDLE {
        let Ok(Some(mut r)) = listener.recv_timeout(Duration::from_secs(5)) else {
            continue;
        };
        let mut mime = "application/octet-stream";
        let result = if header(&r, "Host") != host {
            Ok((403, vec![]))
        } else if r.method().as_str() == "GET" {
            let (kind, content) = match r.url() {
                "/" => (
                    "text/html; charset=UTF-8",
                    include_str!("../nextcloud/lookout/desktop.html"),
                ),
                "/workspace.js" => (
                    "text/javascript",
                    include_str!("../nextcloud/lookout/js/workspace.js"),
                ),
                "/ical.js" => (
                    "text/javascript",
                    include_str!("../nextcloud/lookout/js/ical.js"),
                ),
                "/style.css" => (
                    "text/css",
                    include_str!("../nextcloud/lookout/css/style.css"),
                ),
                _ => {
                    let _ = r.respond(Response::empty(404));
                    continue;
                }
            };
            mime = kind;
            Ok((200, content.as_bytes().to_vec()))
        } else if r.method().as_str() == "POST"
            && header(&r, "Origin") == origin
            && header(&r, "X-Lookout") == secret
        {
            last = Instant::now();
            state.api(&mut r)
        } else {
            Ok((403, vec![]))
        };
        let (code, data) = result.unwrap_or_else(|e| (400, e.to_string().into_bytes()));
        let mut response = Response::from_data(data).with_status_code(code);
        for (k, v) in [
            ("Content-Type", mime),
            ("Cache-Control", "no-store"),
            ("X-Content-Type-Options", "nosniff"),
            ("Referrer-Policy", "no-referrer"),
            (
                "Content-Security-Policy",
                "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
            ),
        ] {
            response.add_header(tiny_http::Header::from_bytes(k, v).unwrap())
        }
        let _ = r.respond(response);
    }
}
impl Nimbra {
    pub(super) fn cloud_workspace(
        &mut self,
        at: Option<usize>,
        paths: Vec<std::path::PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = self.cloud_open(at, paths, None, cx) {
            self.say_failure(e.to_string());
            cx.notify()
        }
    }
    pub(super) fn manage_lookout(&mut self, section: &str, cx: &mut Context<Self>) {
        if let Err(e) = self.cloud_open(None, vec![], Some(section), cx) {
            self.say_failure(e.to_string());
            cx.notify()
        }
    }
    fn cloud_open(
        &mut self,
        at: Option<usize>,
        local: Vec<std::path::PathBuf>,
        manage: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let mut client = None;
        let mut attachments = vec![];
        let draft = if at.is_none() && manage.is_none() {
            self.compose.as_ref().map(|c| c.serial)
        } else {
            None
        };
        let mut meta = json!({"draft":draft.is_some(),"sources":[],"threshold":threshold()});
        if let Some(i) = at {
            let m = self.open_mail().context("Open a message first")?;
            let h = self
                .message_header_at(i)
                .context("Message no longer open")?;
            client = self.client_for(Some(self.account_of(&m)));
            let blocks = if i == 0 {
                m.body.as_slice()
            } else {
                m.earlier[i - 1].blocks.as_slice()
            };
            let body = blocks
                .iter()
                .map(|b| b.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let mut names = vec![raw_source::eml_filename(m.shown_subject().as_ref(), &h.key)];
            attachments = h.attachments;
            names.extend(attachments.iter().map(|a| mail::safe_file_name(&a.name)));
            meta = json!({"key":h.key,"mid":h.message_id,"link":crate::links::message_link(&h.message_id),"subject":m.shown_subject().to_string(),"body":body,"from":h.from.name,"email":h.from.address,"sources":names,"draft":false});
            meta["thread"] = json!(key(&m, &self.account_id));
        } else if let Some(section) = manage {
            meta["manage"] = json!(section);
            if section == "labels"
                && let Some(m) = self.open_mail()
            {
                meta["thread"] = json!(key(&m, &self.account_id));
                meta["subject"] = json!(m.subject)
            }
        } else if let Some(c) = &self.compose {
            meta["subject"] = json!(c.subject.read(cx).text());
            meta["body"] = json!(c.typed(cx));
            meta["sources"] = json!(
                local
                    .iter()
                    .filter_map(|p| p.file_name().map(|f| f.to_string_lossy()))
                    .collect::<Vec<_>>()
            );
            meta["oversize"] = json!(!local.is_empty());
        }
        meta["space"] = json!(self.settings.active_space_id());
        let mut spaces = self
            .settings
            .spaces
            .iter()
            .map(|s| json!({"id":s.id,"name":s.name}))
            .collect::<Vec<_>>();
        if spaces.is_empty() {
            spaces.push(json!({"id":"","name":"Default"}))
        }
        meta["spaces"] = json!(spaces);
        let listener = tiny_http::Server::http("127.0.0.1:0")
            .map_err(|_| anyhow::anyhow!("Cannot open the local workspace"))?;
        let host = listener.server_addr().to_ip().unwrap().to_string();
        let mut random = [0; 32];
        getrandom::fill(&mut random).map_err(std::io::Error::other)?;
        let secret = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random);
        let address = format!("http://{host}/#{secret}");
        let (tx, mut rx) = mpsc::unbounded::<Action>();
        let ordinary = local.clone();
        let state = WindowData {
            meta,
            client,
            attachments,
            local,
            tx,
            pending: None,
            bound: None,
            login_space: String::new(),
        };
        std::thread::Builder::new()
            .name("lookout-workspace".into())
            .spawn(move || serve(listener, state, secret, host))?;
        cx.spawn(async move |this, cx| {
            while let Some((action, bytes, ack)) = rx.next().await {
                let result = this
                    .update(cx, |this, cx| {
                        if action == "refresh" {
                            this.lookout_filter = None;
                            this.list_changed(cx);
                            cx.notify();
                            return true;
                        }
                        let Some(serial) = draft else { return false };
                        this.on_serial(serial, cx, |this, cx| {
                            let Some(c) = this.compose.as_mut() else {
                                return false;
                            };
                            let (kind, name) = action.split_once(':').unwrap_or_default();
                            match kind {
                                "file" => {
                                    if c.used_attachment_bytes() + bytes.len() as u64
                                        > mail::ATTACHMENT_LIMIT
                                    {
                                        return false;
                                    }
                                    c.files.push(mail::OutgoingFile {
                                        name: mail::safe_file_name(name),
                                        mime: mail::mime_for(name).into(),
                                        bytes,
                                    });
                                }
                                "text" => {
                                    let Ok(text) = String::from_utf8(bytes) else {
                                        return false;
                                    };
                                    if c.rich {
                                        let Some(editor) = &this.editor else {
                                            return false;
                                        };
                                        editor.insert_plain(&text)
                                    } else {
                                        let whole = format!("{}\n\n{}", c.typed(cx), text);
                                        this.replace_plain_lines(&whole, cx)
                                    }
                                }
                                "to" => {
                                    let Ok(list) = serde_json::from_slice::<Vec<String>>(&bytes)
                                    else {
                                        return false;
                                    };
                                    if list.is_empty()
                                        || list.len() > 200
                                        || list.iter().any(|e| {
                                            !e.contains('@')
                                                || e.contains(['\r', '\n', ',', ';', '<', '>', ' '])
                                        })
                                    {
                                        return false;
                                    }
                                    for e in list {
                                        if !c.chips[0].contains(&e) {
                                            c.chips[0].push(e)
                                        }
                                    }
                                }
                                "ordinary" => {
                                    this.attach_files(ordinary.clone(), cx);
                                    return true;
                                }
                                _ => return false,
                            }
                            this.composer_changed(cx);
                            cx.notify();
                            true
                        })
                        .unwrap_or(false)
                    })
                    .unwrap_or(false);
                let _ = ack.send(result);
            }
        })
        .detach();
        cx.open_url(&address);
        Ok(())
    }
}
pub(super) fn threshold() -> u64 {
    var("SHARE_MIB").parse::<u64>().unwrap_or(20).clamp(1, 128) * 1024 * 1024
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dav_methods_and_bytes_reach_the_server() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}/dav", server.server_addr());
        let handle = std::thread::spawn(move || {
            for method in ["PROPFIND", "REPORT", "MKCOL", "PUT", "GET", "DELETE"] {
                let mut request = server
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap()
                    .unwrap();
                assert_eq!(request.method().as_str(), method);
                let mut body = Vec::new();
                request.as_reader().read_to_end(&mut body).unwrap();
                request
                    .respond(Response::from_data(body).with_status_code(207))
                    .unwrap();
            }
        });
        for method in ["PROPFIND", "REPORT", "MKCOL", "PUT", "GET", "DELETE"] {
            let body: &[u8] = match method {
                "PUT" => b"a\0b",
                "PROPFIND" | "REPORT" => b"<test/>",
                _ => b"",
            };
            let (code, result) = remote(method, &url, &[], body).unwrap();
            assert_eq!(code, 207);
            assert_eq!(result, body);
        }
        handle.join().unwrap();
    }

    #[test]
    fn paths_are_constrained() {
        assert!(dav_path("ocs/v2.php/cloud/user?format=json", "GET"));
        assert!(!dav_path("ocs/v2.php/cloud/user", "PUT"));
        assert!(dav_path("remote.php/dav/files/test/A%20B", "PUT"));
        assert!(dav_path(
            "ocs/v2.php/apps/files_sharing/api/v1/shares/42?format=json",
            "DELETE"
        ));
        for p in [
            "//evil.test",
            "https://other.test",
            "remote.php/dav/files/../x",
            "remote.php/dav/files/%2E%2e/x",
            "ocs/v2.php/cloud/users",
        ] {
            assert!(!dav_path(p, "GET"))
        }
        assert!(!dav_path("remote.php/dav/files/alice/x", "DELETE"));
    }
}
