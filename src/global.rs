// A global window has a read-only capability. Writes require opening a separate
// workspace pinned to the chosen account. Credentials never enter its page.
const GLOBAL_TABS: [&str; 7] = [
    "calendar", "tasks", "contacts", "talk", "files", "search", "summary",
];

fn global_path(path: &str, method: &str, uid: &str) -> bool {
    if !dav_path(path, method) || path.contains('#') {
        return false;
    }
    if method == "GET" {
        return path == "ocs/v2.php/apps/spreed/api/v4/room?format=json";
    }
    if !matches!(method, "PROPFIND" | "REPORT") || path.contains('?') {
        return false;
    }
    ["files/", "calendars/", "addressbooks/users/"]
        .iter()
        .any(|area| {
            let Some(tail) = path
                .strip_prefix("remote.php/dav/")
                .and_then(|s| s.strip_prefix(area))
            else {
                return false;
            };
            let Some((owner, _)) = tail.split_once('/') else {
                return false;
            };
            !uid.is_empty()
                && !owner.contains(['&', '='])
                && url::form_urlencoded::parse(format!("id={owner}").as_bytes())
                    .next()
                    .is_some_and(|(_, s)| s == uid)
        })
}

impl WindowData {
    fn global_read(&self, r: &WorkspaceRequest, buf: &[u8]) -> Result<Reply> {
        match r.route.as_str() {
            "/context" => return ok(self.meta.clone()),
            "/mail-calendar" => {
                ensure!(
                    self.meta["autoCalendar"] == true && crate::sidebar_prefs::load().auto_calendar,
                    "Auto Populate is off"
                );
                let v: V = serde_json::from_slice(buf)?;
                let id = field(&v, "id")?;
                let db = self
                    .indexes
                    .get(id)
                    .and_then(std::sync::Weak::upgrade)
                    .context("Mail index unavailable")?;
                let client = self
                    .invitation_clients
                    .get(id)
                    .and_then(std::sync::Weak::upgrade)
                    .context("Mail account offline")?;
                let files = db.files(
                    &nimbra_core::mailstore::FileFilter {
                        kinds: vec![mail::FileKind::Invite],
                        from: None,
                        name: String::new(),
                    },
                    50,
                )?;
                let mut seen = std::collections::HashSet::new();
                let mut events = Vec::new();
                let mut size = 0;
                let mut skipped = 0;
                for f in files {
                    if f.attachment.size > 1048576 || size >= 8388608 {
                        skipped += 1;
                        continue;
                    }
                    let Ok(bytes) = reading::download_attachment(&*client, &f.attachment) else {
                        skipped += 1;
                        continue;
                    };
                    size += bytes.len();
                    if bytes.len() > 1048576 {
                        skipped += 1;
                        continue;
                    }
                    for event in crate::invite::events(&String::from_utf8_lossy(&bytes)) {
                        if !event.uid.is_empty()
                            && !seen.insert((f.from.address.clone(), event.uid.clone()))
                        {
                            continue;
                        }
                        let start = match event.start {
                            crate::invite::When::Day(d) => format!("{d}T00:00:00"),
                            crate::invite::When::At(t) => t.to_rfc3339(),
                        };
                        events.push(json!({"name":event.title.as_ref().unwrap_or(&f.subject),"detail":f.from.address,"start":start,"cancelled":event.cancelled,"link":crate::links::message_link(&f.message_id)}));
                    }
                }
                return ok(json!({"events":events,"skipped":skipped}));
            }
            "/local-search" => {
                let v: V = serde_json::from_slice(buf)?;
                let id = field(&v, "id")?;
                let db = self
                    .indexes
                    .get(id)
                    .and_then(std::sync::Weak::upgrade)
                    .context("Mail index unavailable. Reopen the account.")?;
                let q = field(&v, "query")?.trim();
                ensure!(!q.is_empty() && q.len() <= 512, "Enter a shorter search");
                let query = nimbra_core::query::Query::parse(q)
                    .map_err(|_| anyhow::anyhow!("Invalid search"))?;
                let hits = db.search(&query, 200, |_| None)?;
                return ok(json!(hits.iter().map(|m| json!({"name":m.subject,"detail":format!("{} · {}",m.sender,m.snippet),"star":m.starred,
                    "link":m.latest_message_id.as_deref().and_then(crate::links::message_link)})).collect::<Vec<_>>()));
            }
            "/ai-route" | "/expand" | "/result-summary" | "/mail-summary" => {
                return self.ai_request(&r.route, buf);
            }
            "/open-message" => {
                let v: V = serde_json::from_slice(buf)?;
                let link = field(&v, "link")?;
                ensure!(
                    crate::links::parse(link).is_some(),
                    "Invalid message reference"
                );
                let (tx, _) = oneshot::channel();
                self.tx
                    .unbounded_send((format!("message:{link}"), vec![], tx))
                    .map_err(|_| anyhow::anyhow!("Tab closed"))?;
                return ok(json!(true));
            }
            "/open-account" => {
                let v: V = serde_json::from_slice(buf)?;
                let id = field(&v, "id")?;
                let tab = field(&v, "tab")?;
                ensure!(
                    matches!(tab, "calendar" | "tasks" | "contacts" | "talk" | "files")
                        && self.allowed_profile(id).is_ok(),
                    "Account or tab unavailable"
                );
                let room = v["room"].as_str().unwrap_or_default();
                ensure!(
                    room.is_empty()
                        || (tab == "talk"
                            && room.len() <= 128
                            && room
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')),
                    "Invalid room ID"
                );
                let (tx, rx) = oneshot::channel();
                self.tx
                    .unbounded_send((format!("pinned:{tab}:{id}"), room.as_bytes().to_vec(), tx))
                    .map_err(|_| anyhow::anyhow!("Window closed"))?;
                ensure!(
                    futures::executor::block_on(rx).unwrap_or(false),
                    "Could not open this account"
                );
                return ok(json!(true));
            }
            "/global-read" => {}
            _ => anyhow::bail!("Read-only workspace"),
        }
        let id = header(r, "X-Account");
        let p = self.allowed_profile(id)?;
        let path = header(r, "X-Path");
        let method = header(r, "X-Method");
        ensure!(
            global_path(path, method, &p.uid),
            "Resource outside account"
        );
        let s = profile_session(&p)?;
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
        if method != "GET" {
            headers.extend([
                ("Depth", "1"),
                ("Content-Type", "application/xml; charset=utf-8"),
            ]);
        }
        let reply = remote(method, url.as_str(), &headers, buf)?;
        self.allowed_profile(id)?;
        Ok(reply)
    }
    fn allowed_profile(&self, id: &str) -> Result<Profile> {
        let p = data(|d| d.profiles.iter().find(|p| p.id == id).cloned())?
            .context("Account removed")?;
        ensure!(
            self.meta["cloud"]
                .as_array()
                .is_some_and(|list| list.iter().any(|a| a["id"] == id
                    && a["space"] == p.space
                    && a["base"] == p.base
                    && a["uid"] == p.uid)),
            "Account changed. Reopen this tab."
        );
        Ok(p)
    }
}

#[cfg(test)]
mod global_tests {
    use super::*;
    #[test]
    fn scoped_reads_only() {
        let files = "remote.php/dav/files/me/";
        assert!(global_path(files, "PROPFIND", "me"));
        assert!(global_path(
            "remote.php/dav/calendars/ada%40example.org/work/",
            "REPORT",
            "ada@example.org"
        ));
        assert!(!global_path(files, "PROPFIND", "bob"));
        assert!(!global_path(files, "PUT", "me"));
        assert!(!global_path(
            "remote.php/dav/files/me/%2e%2e/bob/",
            "PROPFIND",
            "me"
        ));
        assert!(!global_path("ocs/v2.php/cloud/user", "GET", "me"));
    }
}
