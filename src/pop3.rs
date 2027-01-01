//! POP3 is a download protocol. UIDL identifies remote messages and local deletion
//! keeps a tombstone. We never send DELE. Flags, drafts and sent copies stay local.
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nimbra_core::{
    mail::{self, *},
    mime,
    servers::{self, Secret, Security, Servers},
    settings::AccountRef,
    smime,
    store::Store,
    tls,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, BufReader, Read, Write},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
const LIMIT: usize = 128 * 1024 * 1024;
pub(super) fn is_pop(id: &str) -> bool {
    id.len() == 16 && id.starts_with("9030")
}
fn line(r: &mut impl BufRead) -> Result<Vec<u8>> {
    let mut v = vec![];
    r.take(1024 * 1024).read_until(b'\n', &mut v)?;
    ensure!(
        v.ends_with(b"\r\n"),
        "Incomplete or excessive POP3 response"
    );
    v.truncate(v.len() - 2);
    Ok(v)
}
fn expect(r: &mut impl BufRead) -> Result<()> {
    let v = line(r)?;
    ensure!(
        v == b"+OK" || v.starts_with(b"+OK "),
        "POP3 command refused"
    );
    Ok(())
}
fn command<T: Read + Write>(r: &mut BufReader<T>, cmd: &str) -> Result<()> {
    ensure!(!cmd.contains(['\r', '\n', '\0']), "Invalid POP3 command");
    write!(r.get_mut(), "{cmd}\r\n")?;
    r.get_mut().flush()?;
    expect(r)
}
fn multiline(r: &mut impl BufRead) -> Result<Vec<u8>> {
    let mut buf = vec![];
    loop {
        let v = line(r)?;
        if v == b"." {
            return Ok(buf);
        }
        ensure!(
            buf.len() + v.len() + 2 <= LIMIT,
            "POP3 response exceeds 128 MiB"
        );
        buf.extend_from_slice(v.strip_prefix(b".").unwrap_or(&v));
        buf.extend_from_slice(b"\r\n");
    }
}
fn login(s: &Servers, pw: &str) -> Result<BufReader<tls::TlsStream>> {
    let server = &s.imap;
    s.check()?;
    let stream = if server.security == Security::Tls {
        tls::connect(&server.host, server.port)?
    } else {
        tls::secure(&server.host, || {
            let mut r = BufReader::new(tls::tcp(&server.host, server.port)?);
            expect(&mut r)?;
            command(&mut r, "STLS")?;
            ensure!(r.buffer().is_empty(), "Unexpected bytes during STLS");
            Ok(r.into_inner())
        })?
    };
    let mut r = BufReader::new(stream);
    if server.security == Security::Tls {
        expect(&mut r)?
    }
    command(&mut r, &format!("USER {}", s.username)).context("POP3 username refused")?;
    command(&mut r, &format!("PASS {pw}")).context("POP3 authentication failed")?;
    Ok(r)
}
pub(super) fn check(s: &Servers, pw: &str) -> Result<()> {
    let mut r = login(s, pw)?;
    command(&mut r, "UIDL").context("POP3 requires UIDL support")?;
    uidls(&multiline(&mut r)?)?;
    command(&mut r, "QUIT")
}
fn uidls(bytes: &[u8]) -> Result<Vec<(u32, String)>> {
    let mut rows = vec![];
    let mut seen = HashSet::new();
    for l in std::str::from_utf8(bytes)?.lines() {
        let mut fields = l.split_ascii_whitespace();
        let n = fields
            .next()
            .context("Missing message number")?
            .parse::<u32>()?;
        let uid = fields.next().context("Missing UIDL")?;
        ensure!(
            n > 0
                && uid.len() <= 70
                && uid.bytes().all(|b| b.is_ascii_graphic())
                && fields.next().is_none()
                && seen.insert(uid),
            "Invalid or duplicate POP3 UIDL"
        );
        rows.push((n, uid.to_string()))
    }
    Ok(rows)
}
#[derive(Default, Serialize, Deserialize)]
struct Index {
    seen: HashSet<String>,
    rows: Vec<Summary>,
    labels: Vec<Label>,
    generation: u64,
}
struct Pop {
    account: String,
    email: String,
    s: Servers,
    pw: String,
    store: OnceLock<Arc<Store>>,
    index: Mutex<Option<Index>>,
    sync: Mutex<Option<Instant>>,
    writes: AtomicU64,
}
pub(super) fn client(a: &AccountRef, pw: String) -> Option<Arc<Client>> {
    Some(Arc::new(Pop {
        account: a.id.clone(),
        email: a.email.clone(),
        s: a.servers.clone()?,
        pw,
        store: OnceLock::new(),
        index: Mutex::new(None),
        sync: Mutex::new(None),
        writes: AtomicU64::new(0),
    }))
}
fn has(s: &Summary, tag: &str) -> bool {
    s.labels.iter().any(|l| l == tag)
}
fn matches_view(s: &Summary, v: View, label: Option<&str>) -> bool {
    if has(s, "TRASH") {
        return v == View::Trash;
    }
    if has(s, "SPAM") {
        return v == View::Spam;
    }
    match v {
        View::Label(_) => label.is_some_and(|l| has(s, l)),
        View::AllMail => true,
        View::Starred => s.starred,
        View::Sent => has(s, "SENT"),
        View::Drafts => has(s, "DRAFT"),
        View::Done => has(s, "ARCHIVE"),
        View::Inbox => has(s, "INBOX"),
        View::Promotions | View::Other => has(s, "INBOX") && has(s, "CATEGORY_PROMOTIONS"),
        View::Primary | View::Priority => has(s, "INBOX") && !has(s, "CATEGORY_PROMOTIONS"),
        _ => false,
    }
}
impl Pop {
    fn store(&self) -> Result<&Store> {
        if self.store.get().is_none() {
            let _ = self.store.set(Arc::new(Store::open(&self.account)?));
        }
        Ok(self.store.get().unwrap())
    }
    fn read<R>(&self, f: impl FnOnce(&Index) -> R) -> Result<R> {
        let mut guard = self.index.lock().unwrap();
        if guard.is_none() {
            let store = self.store()?;
            *guard = Some(match store.load("pop-index") {
                Some(index) => index,
                None if store.names("pop-index").is_empty() => Index::default(),
                None => anyhow::bail!("Cannot read the encrypted POP3 index"),
            })
        }
        Ok(f(guard.as_ref().unwrap()))
    }
    fn update<R>(&self, f: impl FnOnce(&mut Index) -> Result<R>) -> Result<R> {
        self.read(|_| ())?;
        let mut g = self.index.lock().unwrap();
        let d = g.as_mut().context("POP3 index must be reopened")?;
        let result = f(d)?;
        d.generation += 1;
        if let Err(e) = self.store()?.save("pop-index", d) {
            *g = None;
            return Err(e);
        }
        self.writes.fetch_add(1, Ordering::Relaxed);
        Ok(result)
    }
    fn raw(&self, id: &str) -> Result<Vec<u8>> {
        let s: String = self
            .store()?
            .load(&format!("pop-{id}"))
            .context("Message unavailable locally")?;
        Ok(STANDARD.decode(s)?)
    }
    fn put(&self, id: &str, bytes: &[u8], folder: &str, uid: Option<String>) -> Result<()> {
        let h = mime::headers(bytes).context("Invalid message headers")?;
        let m = mime::message(bytes, id, &Receiver::Nobody, &smime::Keys::none())
            .context("Invalid message")?;
        let mut labels = vec![folder.to_string()];
        if m.unsubscribe.is_some() || m.on_list {
            labels.push("CATEGORY_PROMOTIONS".into())
        } else if folder == "INBOX" {
            labels.push("CATEGORY_PERSONAL".into())
        }
        if folder == "INBOX" {
            labels.push("UNREAD".into())
        }
        let row = Summary {
            id: id.to_owned(),
            sender: m.sender,
            sender_address: m.from.address.clone(),
            brand_domain: None,
            authenticity: m.authenticity,
            proof: m.proof,
            subject: h.subject,
            snippet: m.snippet,
            timestamp_ms: m.timestamp_ms,
            received_ms: None,
            arrived_ms: None,
            message_count: 1,
            unread: folder == "INBOX",
            starred: false,
            message_labels: vec![labels.clone()],
            labels,
            senders: vec![m.from.address],
            message_ids: vec![m.message_id],
            has_attachments: Some(!m.attachments.is_empty()),
            has_invite: Some(
                m.attachments
                    .iter()
                    .any(|a| is_invite_file(&a.name, &a.mime)),
            ),
            people: vec![],
            shapes: vec![],
        };
        self.store()?
            .save(&format!("pop-{id}"), &STANDARD.encode(bytes))?;
        self.update(|d| {
            if let Some(uid) = uid {
                d.seen.insert(uid);
            }
            d.rows.retain(|s| s.id != id);
            d.rows.push(row);
            Ok(())
        })
    }
    fn fetch(&self) -> Result<Vec<String>> {
        let mut last = self.sync.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(20)) {
            return Ok(vec![]);
        }
        let mut r = login(&self.s, &self.pw)?;
        command(&mut r, "UIDL")?;
        let list = uidls(&multiline(&mut r)?)?;
        let mut added = vec![];
        for (n, uid) in list.into_iter().rev() {
            if self.read(|d| d.seen.contains(&uid))? {
                continue;
            }
            command(&mut r, &format!("RETR {n}"))?;
            let raw = multiline(&mut r)?;
            let id = mail::random_hex(16)?;
            self.put(&id, &raw, "INBOX", Some(uid))?;
            added.push(id);
            if added.len() == 50 {
                break;
            }
        }
        let _ = command(&mut r, "QUIT");
        *last = Some(Instant::now());
        Ok(added)
    }
    fn encode(&self, o: &Outgoing, draft: bool) -> Result<Vec<u8>> {
        ensure!(
            !o.protection.sign && !o.protection.encrypt,
            "Protected POP3 sending is unavailable"
        );
        for text in [&o.to, &o.cc, &o.bcc, &o.subject, &self.email] {
            ensure!(
                !text.contains(['\r', '\n', '\0']),
                "Unexpected control character in message header"
            );
        }
        let mut b = mail_builder::MessageBuilder::new()
            .from(self.email.clone())
            .subject(o.subject.clone())
            .text_body(o.body.clone());
        if let Some(html) = &o.html {
            b = b.html_body(html.clone())
        }
        if let Some(reply) = &o.reply
            && let Some(id) = normal_message_id(&reply.message_id)
        {
            b = b.in_reply_to(id.trim_matches(['<', '>']).to_string())
        }
        let (to, cc, bcc) = match o.recipients() {
            Ok(fields) => fields,
            Err(_) if draft => (vec![o.to.clone()], vec![o.cc.clone()], vec![o.bcc.clone()]),
            Err(e) => return Err(e),
        };
        if !o.to.is_empty() {
            b = b.to(to)
        }
        if !o.cc.is_empty() {
            b = b.cc(cc)
        }
        if draft && !o.bcc.is_empty() {
            b = b.bcc(bcc)
        }
        for f in &o.files {
            b = b.attachment(f.mime.clone(), f.name.clone(), f.bytes.clone())
        }
        for f in &o.kept {
            b = b.attachment(
                f.mime.clone(),
                f.name.clone(),
                self.download(&f.message_id, &f.attachment_id)?,
            )
        }
        Ok(b.write_to_vec()?)
    }
}
impl Provider for Pop {
    fn profile(&self) -> Result<(String, String)> {
        self.fetch()?;
        Ok((self.email.clone(), self.read(|d| d.generation.to_string())?))
    }
    fn writes(&self) -> u64 {
        self.writes.load(Ordering::Relaxed)
    }
    fn forget_rows(&self) {}
    fn keep_rows_in(&self, s: &Arc<Store>) {
        let _ = self.store.set(s.clone());
    }
    fn history(&self, start: &str) -> Result<Changes> {
        let added = self.fetch()?;
        self.read(|d| Changes {
            latest: d.generation.to_string(),
            threads: if start == d.generation.to_string() {
                vec![]
            } else {
                d.rows.iter().map(|s| s.id.clone()).collect()
            },
            new_unread_inbox: added,
            new_unread_elsewhere: vec![],
        })
    }
    fn threads_page(
        &self,
        v: View,
        l: Option<&str>,
        limit: usize,
        page: Option<&str>,
    ) -> Result<(Vec<Summary>, Option<String>)> {
        if v == View::Inbox && page.is_none() {
            self.fetch()?;
        }
        let offset = page.unwrap_or("0").parse::<usize>()?;
        self.read(|d| {
            let mut rows = d
                .rows
                .iter()
                .filter(|r| matches_view(r, v, l))
                .collect::<Vec<_>>();
            rows.sort_by_key(|s| std::cmp::Reverse(s.timestamp_ms));
            let end = offset.saturating_add(limit);
            let next = (end < rows.len()).then(|| end.to_string());
            (
                rows.into_iter().skip(offset).take(limit).cloned().collect(),
                next,
            )
        })
    }
    fn page_after(&self, v: View, l: Option<&str>, count: usize) -> Result<Option<String>> {
        self.read(|d| {
            (d.rows.iter().filter(|s| matches_view(s, v, l)).count() > count)
                .then(|| count.to_string())
        })
    }
    fn summary(&self, id: &str, _: bool) -> Result<Summary> {
        self.read(|d| d.rows.iter().find(|s| s.id == id).cloned())?
            .context("Message no longer available")
    }
    fn thread(&self, id: &str) -> Result<Vec<Message>> {
        let s = self.summary(id, false)?;
        let mut m = mime::message(&self.raw(id)?, id, &Receiver::Nobody, &smime::Keys::none())
            .context("Cannot decode POP3 message")?;
        m.unread = s.unread;
        m.draft = has(&s, "DRAFT");
        m.own_copy = m.draft || has(&s, "SENT");
        Ok(vec![m])
    }
    fn download(&self, id: &str, part: &str) -> Result<Vec<u8>> {
        let raw = self.raw(id)?;
        if part == ORIGINAL {
            return Ok(raw);
        }
        mime::attachment(&raw, part, &smime::Keys::none()).context("Attachment unavailable")
    }
    fn change(&self, id: &str, op: Change) -> Result<()> {
        self.update(|d| {
            let s = d
                .rows
                .iter_mut()
                .find(|s| s.id == id)
                .context("Message missing")?;
            let mut tag = |k: &str, on: bool| {
                s.labels.retain(|l| l != k);
                if on {
                    s.labels.push(k.into())
                }
            };
            match op {
                Change::Archive | Change::Unarchive => {
                    tag("ARCHIVE", op == Change::Archive);
                    tag("INBOX", op == Change::Unarchive)
                }
                Change::Trash | Change::Untrash => tag("TRASH", op == Change::Trash),
                Change::Star | Change::Unstar => {
                    s.starred = op == Change::Star;
                    tag("STARRED", s.starred)
                }
                Change::MarkRead | Change::MarkUnread => {
                    s.unread = op == Change::MarkUnread;
                    tag("UNREAD", s.unread)
                }
                Change::Spam | Change::NotSpam => tag("SPAM", op == Change::Spam),
            }
            s.message_labels = vec![s.labels.clone()];
            Ok(())
        })
    }
    fn draft_for_thread(&self, id: &str) -> Result<Draft> {
        self.draft(id)
    }
    fn draft(&self, id: &str) -> Result<Draft> {
        ensure!(has(&self.summary(id, false)?, "DRAFT"), DraftGone);
        mime::draft(&self.raw(id)?, id, id, id, &smime::Keys::none()).context("Draft unavailable")
    }
    fn save_draft(&self, id: Option<&str>, o: &Outgoing) -> Result<SavedDraft> {
        let id = if let Some(id) = id {
            ensure!(has(&self.summary(id, false)?, "DRAFT"), DraftGone);
            id.into()
        } else {
            random_hex(16)?
        };
        let bytes = self.encode(o, true)?;
        self.put(&id, &bytes, "DRAFT", None)?;
        Ok(SavedDraft {
            id: id.clone(),
            message_id: id.clone(),
            thread_id: id,
        })
    }
    fn keep_as_draft(&self, id: Option<&str>, o: &Outgoing) -> Result<SavedDraft> {
        self.save_draft(id, o)
    }
    fn send_draft(&self, id: &str, o: &Outgoing) -> Result<()> {
        self.send_message(o)?;
        let _ = self.delete_draft(id);
        Ok(())
    }
    fn send_saved_draft(&self, id: &str) -> Result<()> {
        self.send_draft(id, &Outgoing::from(&self.draft(id)?))
    }
    fn delete_draft(&self, id: &str) -> Result<()> {
        ensure!(has(&self.summary(id, false)?, "DRAFT"), DraftGone);
        self.remove(id)
    }
    fn send_message(&self, o: &Outgoing) -> Result<()> {
        let raw = self.encode(o, false)?;
        let (to, cc, bcc) = o.recipients()?;
        let recipients = to.into_iter().chain(cc).chain(bcc).collect::<Vec<_>>();
        ensure!(!recipients.is_empty(), "No recipients");
        let pw = if self.s.smtp_has_own_login() {
            servers::stored_smtp_password(&self.account)?.context("Outgoing password missing")?
        } else {
            self.pw.clone()
        };
        let id = random_hex(16)?;
        nimbra_core::smtp::send(
            &self.s.smtp,
            self.s.smtp_username(),
            &Secret::Password(pw),
            &self.email,
            &recipients,
            &raw,
        )?;
        // Never queue a duplicate SMTP delivery on a local storage error.
        if self.put(&id, &raw, "SENT", None).is_err() {
            eprintln!("Lookout: POP3 local sent copy failed")
        }
        Ok(())
    }
    fn delete_thread(&self, id: &str) -> Result<()> {
        let s = self.summary(id, false)?;
        ensure!(has(&s, "TRASH") || has(&s, "SPAM"), "Move to Trash first");
        self.remove(id)
    }
    fn labels(&self) -> Result<Vec<Label>> {
        self.read(|d| d.labels.clone())
    }
    fn create_label(&self, name: &str) -> Result<Label> {
        let l = Label::new(random_hex(12)?, name);
        self.update(|d| {
            d.labels.push(l.clone());
            Ok(l)
        })
    }
    fn rename_label(&self, id: &str, name: &str) -> Result<()> {
        self.update(|d| {
            d.labels
                .iter_mut()
                .find(|l| l.id == id)
                .context("Missing label")?
                .name = name.into();
            Ok(())
        })
    }
    fn delete_label(&self, id: &str) -> Result<()> {
        self.update(|d| {
            ensure!(d.labels.iter().any(|l| l.id == id), "Missing label");
            d.labels.retain(|l| l.id != id);
            for s in &mut d.rows {
                s.labels.retain(|l| l != id);
                s.message_labels = vec![s.labels.clone()]
            }
            Ok(())
        })
    }
    fn add_label(&self, id: &str, l: &str) -> Result<()> {
        self.relabel(id, &[l], &[])
    }
    fn remove_label(&self, id: &str, l: &str) -> Result<()> {
        self.relabel(id, &[], &[l])
    }
    fn relabel(&self, id: &str, add: &[&str], remove: &[&str]) -> Result<()> {
        self.update(|d| {
            let s = d
                .rows
                .iter_mut()
                .find(|s| s.id == id)
                .context("Message missing")?;
            s.labels.retain(|l| !remove.contains(&l.as_str()));
            for &l in add {
                if !has(s, l) {
                    s.labels.push(l.into())
                }
            }
            s.message_labels = vec![s.labels.clone()];
            Ok(())
        })
    }
    fn counts(&self, ids: &[String]) -> HashMap<String, (u32, u32)> {
        self.read(|d| {
            ids.iter()
                .map(|id| {
                    let items = d.rows.iter().filter(|s| {
                        has(s, id)
                            && (!has(s, "TRASH") || id == "TRASH")
                            && (!has(s, "SPAM") || id == "SPAM")
                    });
                    (
                        id.clone(),
                        (
                            items.clone().filter(|s| s.unread).count() as u32,
                            items.count() as u32,
                        ),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
    }
    fn unread_elsewhere(&self) -> Result<u32> {
        Ok(0)
    }
}
impl Pop {
    fn remove(&self, id: &str) -> Result<()> {
        self.update(|d| {
            d.rows.retain(|s| s.id != id);
            Ok(())
        })?;
        self.store()?.remove(&format!("pop-{id}"));
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uidl_is_stable_across_renumbering() {
        assert_eq!(
            uidls(b"5 abc\r\n").unwrap()[0].1,
            uidls(b"1 abc\r\n").unwrap()[0].1
        );
        assert!(uidls(b"1 abc\r\n2 abc\r\n").is_err());
        assert!(uidls(b"1 bad command\r\n").is_err());
    }
    #[test]
    fn unstuff_and_require_terminator() {
        assert_eq!(
            multiline(&mut &b"..foo\r\n\r\n.\r\n"[..]).unwrap(),
            b".foo\r\n\r\n"
        );
        assert!(multiline(&mut &b"partial\r\n"[..]).is_err());
    }

    #[test]
    fn local_inbox_survives_reopen_and_keeps_server_ids() {
        let p = Pop {
            account: "9030000000000001".into(),
            email: "me@example.org".into(),
            s: servers::gmail("me@example.org"),
            pw: String::new(),
            store: OnceLock::new(),
            index: Mutex::new(None),
            sync: Mutex::new(Some(Instant::now())),
            writes: AtomicU64::new(0),
        };
        p.keep_rows_in(&Arc::new(Store::temp()));
        let raw=b"From: Sender <sender@example.org>\r\nSubject: POP3 test\r\nMessage-ID: <x@example.org>\r\nTo: me@example.org\r\nDate: Fri, 1 Jan 2027 10:00:00 +0200\r\n\r\nHello\r\n";
        p.put("abc", raw, "INBOX", Some("uid1".into())).unwrap();
        *p.index.lock().unwrap() = None;
        let rows = p.threads_page(View::Inbox, None, 10, None).unwrap().0;
        assert_eq!(rows[0].subject, "POP3 test");
        assert_eq!(p.download("abc", ORIGINAL).unwrap(), raw);
        assert_eq!(
            p.thread("abc").unwrap()[0].from.address,
            "sender@example.org"
        );
        p.change("abc", Change::MarkRead).unwrap();
        assert!(!p.summary("abc", false).unwrap().unread);
        p.change("abc", Change::Trash).unwrap();
        assert!(
            p.threads_page(View::Inbox, None, 10, None)
                .unwrap()
                .0
                .is_empty()
        );
        p.delete_thread("abc").unwrap();
        assert!(p.read(|d| d.seen.contains("uid1")).unwrap());
        let o = Outgoing {
            to: "other@example.org".into(),
            subject: "Example".into(),
            body: "Test".into(),
            bcc: "hidden@example.org".into(),
            ..Default::default()
        };
        let d = p.save_draft(None, &o).unwrap();
        assert_eq!(p.draft(&d.id).unwrap().subject, "Example");
        assert!(
            !String::from_utf8_lossy(&p.encode(&o, false).unwrap()).contains("hidden@example.org")
        );
    }
}
