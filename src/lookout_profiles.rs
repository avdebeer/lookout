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
    pub(in crate::app) fn lookout_sidebar(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let mut group = div()
            .flex()
            .flex_col()
            .gap(dp(2.))
            .px(dp(8.))
            .py(dp(5.))
            .text_size(dp(13.))
            .text_color(t.text2);
        let mut names = Vec::new();
        for (key, title, visible) in [
            (
                "lookout-categories",
                "Inbox Categories",
                self.sidebar_prefs.categories,
            ),
            ("lookout-tags", "Tags", self.sidebar_prefs.tags),
        ] {
            if !visible {
                continue;
            }
            let open = !self.settings.collapsed.iter().any(|s| s == key);
            names.push((
                format!("{} {title}", if open { "▾" } else { "▸" }),
                None,
                key,
            ));
            if !open {
                continue;
            }
            if key == "lookout-categories" {
                for name in data(|d| {
                    d.categories
                        .iter()
                        .map(|r| r.name.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
                {
                    names.push((name.clone(), Some(format!("category:{name}")), key));
                }
            } else {
                for name in data(|d| d.labels.clone()).unwrap_or_default() {
                    names.push((name.clone(), Some(format!("label:{name}")), key));
                }
            }
        }
        for (i, (name, filter, key)) in names.into_iter().enumerate() {
            let active = filter.is_some() && self.lookout_filter == filter;
            let manager = filter.is_none() && key == "lookout-categories";
            let row = div()
                .flex_1()
                .id(("lookout-row", i))
                .role(gpui::Role::Button)
                .aria_label(SharedString::from(name.clone()))
                .cursor_pointer()
                .rounded(dp(5.))
                .px(dp(8.))
                .py(dp(4.))
                .when(active, |d| d.bg(t.hover))
                .hover(|d| d.bg(t.hover))
                .child(if active { format!("✓ {name}") } else { name })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if filter.is_none() {
                        this.toggle_fold(key, cx);
                        return;
                    }
                    let next = filter
                        .clone()
                        .filter(|k| Some(k) != this.lookout_filter.as_ref());
                    this.go_to(View::Inbox, cx);
                    this.lookout_filter = next;
                    this.list_changed(cx);
                    cx.notify()
                }));
            let line = div().flex().items_center().child(row);
            group = group.child(if manager {
                line.child(
                    div()
                        .id("manage-categories")
                        .role(gpui::Role::Button)
                        .aria_label("Add or manage inbox categories")
                        .cursor_pointer()
                        .rounded(dp(5.))
                        .px(dp(8.))
                        .py(dp(4.))
                        .hover(|d| d.bg(t.hover))
                        .child("+")
                        .on_click(
                            cx.listener(|this, _, _, cx| this.manage_lookout("categories", cx)),
                        ),
                )
            } else {
                line
            });
        }
        group.into_any_element()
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
            |d| json!({"profiles":d.profiles.iter().filter(|p|!self.management() && p.space==self.space()).collect::<Vec<_>>(),"labels":d.labels,"assigned":d.assignments.get(self.meta["thread"].as_str().unwrap_or(""))}),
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
        self.bound = Some(Session {
            base,
            uid: p.uid.clone(),
            auth: field(&v, "auth")?.into(),
            id: p.id.clone(),
            space: p.space,
        });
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
