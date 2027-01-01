use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Profile {
    #[serde(default)]
    pub(super) name: String,
    pub(super) id: String,
    pub(super) space: String,
    pub(super) uid: String,
    pub(super) base: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Registry {
    profiles: Vec<Profile>,
    #[serde(default = "default_rules")]
    categories: Vec<InboxRule>,
    labels: Vec<String>,
    assignments: HashMap<String, Vec<String>>,
}
impl Default for Registry {
    fn default() -> Self {
        Self {
            profiles: vec![],
            categories: default_rules(),
            labels: ["Personal", "Business", "Meeting", "Accounting"]
                .map(String::from)
                .to_vec(),
            assignments: HashMap::new(),
        }
    }
}
fn path() -> Result<std::path::PathBuf> {
    Ok(nimbra_core::paths::data_dir()
        .context("Data folder unavailable")?
        .join("lookout-profiles.json"))
}
fn load() -> Result<Registry> {
    match std::fs::read(path()?) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
        Err(e) => Err(e.into()),
    }
}
static DATA: LazyLock<Mutex<Result<Registry>>> = LazyLock::new(|| Mutex::new(load()));
fn data<T>(f: impl FnOnce(&Registry) -> T) -> Result<T> {
    let guard = DATA.lock().unwrap();
    Ok(f(guard.as_ref().map_err(|_| {
        anyhow::anyhow!("Cannot read Lookout profiles")
    })?))
}
fn change(f: impl FnOnce(&mut Registry) -> Result<()>) -> Result<()> {
    let mut guard = DATA.lock().unwrap();
    let mut d = guard
        .as_ref()
        .map_err(|_| anyhow::anyhow!("Cannot read Lookout profiles"))?
        .clone();
    f(&mut d)?;
    let file = path()?;
    std::fs::create_dir_all(file.parent().unwrap())?;
    let mut temp = tempfile::NamedTempFile::new_in(file.parent().unwrap())?;
    serde_json::to_writer(&mut temp, &d)?;
    temp.as_file().sync_all()?;
    temp.persist(file)?;
    *guard = Ok(d);
    Ok(())
}
pub(in crate::app) fn retention_chosen() -> bool {
    path().is_ok_and(|p| p.with_file_name("retention-chosen").exists())
}
pub(in crate::app) fn note_retention() {
    if let Ok(p) = path() {
        let _ = std::fs::write(p.with_file_name("retention-chosen"), b"1");
    }
}
fn key(m: &Mail, account: &str) -> String {
    format!(
        "{}:{}",
        m.account.as_deref().unwrap_or(account),
        m.id.as_deref().unwrap_or(&m.header.key)
    )
}
fn category(m: &Mail, email: &str) -> &'static str {
    if m.has_invite == Some(true)
        || m.header
            .attachments
            .iter()
            .any(|a| a.name.to_lowercase().ends_with(".ics"))
    {
        return "Calendar";
    }
    if m.header.unsubscribe.is_some()
        || m.header.on_list
        || m.labels.iter().any(|l| l == "CATEGORY_PROMOTIONS")
        || m.sender_address.to_lowercase().contains("newsletter")
    {
        return "Newsletters";
    }
    if let Some((_, domain)) = email.rsplit_once('@')
        && m.sender_address
            .rsplit_once('@')
            .is_some_and(|(_, d)| d.eq_ignore_ascii_case(domain))
    {
        return "Team";
    }
    "Other"
}
impl Nimbra {
    pub(in crate::app) fn lookout_matches(&self, i: usize, filter: &str) -> bool {
        let m = &self.mails[i];
        if let Some(name) = filter.strip_prefix("label:") {
            return data(|d| {
                d.assignments
                    .get(&key(m, &self.account_id))
                    .is_some_and(|a| a.iter().any(|n| n == name))
            })
            .unwrap_or(false);
        }
        let email = self
            .settings
            .accounts
            .iter()
            .find(|a| a.id == self.account_of(m))
            .map_or("", |a| a.email.as_str());
        let Some(name) = filter.strip_prefix("category:") else {
            return false;
        };
        let rule = data(|d| d.categories.iter().find(|r| r.name == name).cloned())
            .ok()
            .flatten();
        rule.is_some_and(|r| {
            r.matches(&InboxFields {
                sender: &m.sender_address,
                subject: &m.subject,
                preview: &m.snippet,
                attachment: !m.header.attachments.is_empty(),
                original: category(m, email),
            })
        })
    }
    pub(in crate::app) fn local_sidebar_names(&self) -> (Vec<String>, Vec<String>) {
        if self.is_demo() {
            return Default::default();
        }
        data(|d| {
            (
                d.categories.iter().map(|r| r.name.clone()).collect(),
                d.labels.clone(),
            )
        })
        .unwrap_or_default()
    }
}
impl WindowData {
    fn space(&self) -> &str {
        self.meta["space"].as_str().unwrap_or("")
    }
    fn management(&self) -> bool {
        self.meta["manage"].is_string()
    }
    fn category_update(&self, v: V) -> Result<Reply> {
        ensure!(
            self.meta["manage"] == "categories",
            "Open the category manager first"
        );
        change(|d| edit_rules(&mut d.categories, &v))?;
        let (tx, _) = oneshot::channel();
        let _ = self.tx.unbounded_send(("refresh".into(), vec![], tx));
        ok(self.profiles()?)
    }
    fn profiles(&self) -> Result<V> {
        if self.meta["manage"] == "categories" {
            return data(|d| json!({"categories":d.categories}));
        }
        data(
            |d| json!({"profiles":d.profiles.iter().filter(|p|!self.management() && p.space==self.space() && self.meta["pin"].as_str().is_none_or(|id|id==p.id)).collect::<Vec<_>>(),"labels":d.labels,"assigned":d.assignments.get(self.meta["thread"].as_str().unwrap_or(""))}),
        )
    }
    fn bind(&mut self, id: &str) -> Result<V> {
        let p = data(|d| d.profiles.iter().find(|p| p.id == id).cloned())?
            .context("Account was removed")?;
        ensure!(
            !self.management() && p.space == self.space(),
            "Account belongs to another Space"
        );
        ensure!(
            self.meta["pin"].as_str().is_none_or(|pin| pin == id),
            "Wrong account"
        );
        self.bound = Some(profile_session(&p)?);
        Ok(json!({"base":p.base,"uid":p.uid,"id":p.id}))
    }
    fn label_update(&self, v: V) -> Result<Reply> {
        let name = field(&v, "name")?.trim();
        let old = v["old"].as_str().unwrap_or("");
        let action = field(&v, "action")?;
        ensure!(
            !name.is_empty() && name.chars().count() <= 48 && !name.chars().any(char::is_control),
            "Choose a label of 1–48 characters"
        );
        change(|d| {
            match action {
                "toggle" => {
                    let k = field(&self.meta, "thread")?;
                    ensure!(d.labels.iter().any(|s| s == name), "Unknown label");
                    let tags = d.assignments.entry(k.to_owned()).or_default();
                    if tags.iter().any(|s| s == name) {
                        tags.retain(|s| s != name)
                    } else {
                        tags.push(name.into())
                    }
                }
                "delete" | "rename" | "add" => {
                    if action != "delete" {
                        ensure!(
                            !d.labels
                                .iter()
                                .any(|s| s != old && s.to_lowercase() == name.to_lowercase()),
                            "Label already exists"
                        )
                    }
                    if action == "add" {
                        d.labels.push(name.into())
                    } else {
                        ensure!(d.labels.iter().any(|s| s == old), "Label was changed");
                        for list in std::iter::once(&mut d.labels).chain(d.assignments.values_mut())
                        {
                            if action == "delete" {
                                list.retain(|s| s != old)
                            } else {
                                for s in list.iter_mut().filter(|s| *s == old) {
                                    *s = name.into()
                                }
                            }
                        }
                        d.assignments.retain(|_, a| !a.is_empty());
                    }
                }
                _ => anyhow::bail!("Unknown label action"),
            }
            Ok(())
        })?;
        let (tx, _) = oneshot::channel();
        let _ = self.tx.unbounded_send(("refresh".into(), vec![], tx));
        ok(self.profiles()?)
    }
}

fn profile_session(p: &Profile) -> Result<Session> {
    let id = p.id.as_str();
    ensure!(
        id.starts_with("c10d") && id.len() == 16 && mail::is_account_id(id),
        "Invalid profile"
    );
    let secret = crate::servers::stored_password(id)?.context("Reconnect this account")?;
    let v: V = serde_json::from_str(&secret)?;
    ensure!(
        v["base"] == p.base && v["uid"] == p.uid,
        "Reconnect this account"
    );
    let base = crate::nextcloud::server(&p.base).context("Invalid server")?;
    Ok(Session {
        base,
        uid: p.uid.clone(),
        auth: field(&v, "auth")?.into(),
        id: p.id.clone(),
        space: p.space.clone(),
    })
}
