# Lookout Mail development roadmap

Updated 1 January 2027 · [Preview setup and limitations](LOOKOUT.md)

The **Thunderbird Functionality Summary** proposal supplies the five phases below. They describe the order for completing and testing features. The earlier Phase 2 Nextcloud connector and AI work continues as the preview for phases 3 and 5. Keep the native mail client usable without Nextcloud or AI. Offline users should be able to read downloaded messages, search, draft and queue outgoing mail.

## 2.0.0 preview status

The desktop sidebar now combines local and server tags and uses the same native controls for Inbox Categories. The ribbon launches [global views](LOOKOUT.md#global-views) with account selection. Account-specific editing stays in separate, pinned workspaces.

Open release work includes embedded native groupware tabs, complete recurrence and invitation reconciliation, recoverable calendar Trash, offline groupware edits, deeper content search, enterprise policy enforcement and the exit tests below. Keep publication and release signing separate from producing preview artifacts.

**Current priority** is to verify the Windows preview with two mail accounts and two Nextcloud accounts across separate Spaces. Resolve incoming authentication errors and prove that POP3 messages survive restarts before moving real archives.

## 1. Core mail and storage — active

**In the preview.** Empty first launch, multiple mail accounts, IMAP, JMAP, native POP3 with SMTP, account Spaces, and Eternity retention for fresh profiles. Each account has a SQLCipher database. POP3 keeps encrypted original messages with a UIDL index and leaves copies on the server. See [local storage](LOOKOUT.md#sidebar-and-local-mail).

**Next**

- Reproduce temporary IMAP login failures against a test mailbox with server logs. Test TLS, STARTTLS, SMTP with a separate login, OAuth2 registration, token refresh and revocation.
- Test POP3 across multiple refresh batches, interrupted downloads, repeated UIDLs and local deletion. Keep remote deletion off. Review aliases and signed mail separately.
- Verify offline search, durable drafts and queued sending across disconnects and crashes. Show ambiguous delivery outcomes before retrying.
- Design a selectable mail location, portable EML export and import, and rebuildable SQLite indexes. Keep encryption by default. Evaluate configurable archive encryption separately from the live store. Provide a verified backup and restore flow with key recovery and optional encrypted Nextcloud archive snapshots. Keep active databases outside sync folders.

**Exit test.** Download over 50 messages, go offline, restart, find old mail, compose, reconnect and check for missing or duplicate mail. Restore a backup into a clean profile and compare message counts, original content and attachments.

## 2. Professional email — active

**In the preview.** The File, Home, View and Help ribbon sits above the mail panes. Inbox categories filter loaded mail. Local labels are editable. Existing mail commands cover search, conversations, replies, forwarding, snooze and archiving.

**Next**

- Verify unified inbox, account and Space boundaries, folders, threaded views, saved searches, quick filters, rules and archive actions on mixed providers. Extend category coverage beyond loaded messages.
- Test rich text and plain text, signatures, templates, identities, reply-all, attachment previews and large-file links. Make ribbon commands keyboard accessible and review translated labels.
- Build Thunderbird migration with a dry run, MBOX and EML import/export, folder and tag mapping, duplicate handling, a failure report and rollback. Preserve source profiles.

**Exit test.** Migrate a test profile twice without duplicates. Compare folders, dates, message IDs and attachments. Verify that replies and rules use the correct sending account.

## 3. Nextcloud groupware — connector preview

**In the preview.** The browser workspace connects multiple Nextcloud accounts to Spaces and offers Files, Contacts, Calendar and Tasks actions. The companion app is optional.

**Next.** Add native contacts and address completion through CardDAV, calendars and tasks through CalDAV, recurring events, invitations, reminders and offline change reconciliation. Complete Filelink-style uploads through WebDAV with share expiry, permissions and revocation.

**Exit test.** Use two servers with overlapping contact names. Switch Spaces, edit offline, resolve a concurrent edit, send a test invitation and revoke a file link. Verify that recipients and uploads stay in the intended account.

## 4. Enterprise and security — planned

Keep Keycloak and SSO in web and Nextcloud apps only. Validate directory lookup, delegated and shared mailboxes, policy management and central configuration. Audit credential separation, update signing and recovery. Test OpenPGP and S/MIME by provider and document unsupported combinations. POP3 encrypted or signed sending remains outside this preview.

**Exit test.** Verify delegation and revocation with separate users, reject a prohibited action, recover keys on a clean installation and test signed and encrypted message round trips.

## 5. Productivity and extensions — partial preview

**In the preview.** Optional local and hosted AI, Nextcloud Assistant, Talk and Deck actions. AI-prepared support requests remain editable drafts. No automatic ticket submission.

**Next.** Add reusable workflows with explicit permissions, preview, confirmation and history. Define a restricted plugin interface. Test provider controls, Talk destinations, Deck board access and attachment consent.

**Exit test.** Disable external AI and confirm that no hosted requests leave the client. Cancel a proposed action and verify that no message, task, card or ticket was created.

## Implementation policy

Use Thunderbird as a functional reference. Review licensing, dependencies, maintenance and security before reusing any component. Record compatibility decisions and migration tests in the relevant pull request. A preview feature still needs live service and platform checks before release.
