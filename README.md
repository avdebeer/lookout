<div align="center">
  <img src="https://raw.githubusercontent.com/avdebeer/lookout/29636dbaae224f92efc6cd41986caf945247f769/assets/LookoutMail.png" width="128" height="128" alt="Lookout Mail lighthouse and envelope">
  <h1>Lookout Mail v2.0.2</h1>
  <p><strong>Desktop email for Windows, Linux and macOS</strong><br>
  Organise mailboxes into Spaces and open Calendar, Tasks and Contacts across accounts.</p>
  <p><a href="https://github.com/avdebeer/lookout/actions?query=branch%3Alookout-mail">Preview downloads</a> · <a href="https://github.com/avdebeer/lookout/blob/lookout-mail/docs/LOOKOUT.md">Setup guide</a> · <a href="https://github.com/avdebeer/lookout/blob/lookout-mail/docs/ROADMAP.md">Roadmap</a> · <a href="https://github.com/avdebeer/lookout/tree/lookout-mail">Source code</a></p>
</div>

<!-- lookout-build -->
[Latest build number and source](https://github.com/avdebeer/lookout/blob/lookout-mail/README.md) · [Live build status and downloads](https://github.com/avdebeer/lookout/actions/workflows/lookout.yml?query=branch%3Alookout-mail)
<!-- /lookout-build -->

## Try the Lookout Mail 2.0.2 preview

Lookout Mail is an independent fork of [Nimbra](https://github.com/nimbra-mail/desktop). You can use it as a standalone mail client or connect Nextcloud accounts to turn an email into a calendar event, save attachments to Files or share a discussion in Talk.

> **Development preview.** The Lookout Mail application is on the [`lookout-mail` branch](https://github.com/avdebeer/lookout/tree/lookout-mail), pending [pull request #1](https://github.com/avdebeer/lookout/pull/1). The application code on `main` still reflects the upstream version. Use a test mailbox and back up important data before trying the preview.

### What changed in 2.0.2

- **Account filters.** Calendar, Tasks and Contacts list mail and Nextcloud accounts across Spaces. Tick any combination or choose All Accounts. Use **Show mail invitations this session** to review invitations with Auto Populate off.
- **Mail accounts.** Create events, tasks and contacts on this device. Tasks also shows flagged messages and Contacts includes people learned from mail. IMAP and POP3 do not sync calendars or address books.
- **Search summaries.** With results on screen, **Home → Summarise** runs the same action as **Summarise results**. Enable **Automatic AI Summary** in Search or Settings → AI for subsequent searches. External processing always asks first.

### Other desktop features

- **Desktop tabs.** Calendar, Tasks and notes, Contacts, Chat, Files and Search open below the ribbon. Close a tab with ×. The first Space stays open. The layers button restores hidden Spaces without changing account assignments.
- **Meetings.** Open Calendar, choose **New event** for an account and select contacts. Send invitations by email, Talk direct message or both. Generate a private video link or explicitly enable guest access. Nextcloud handles email delivery.
- **Chat.** Open a conversation to load history, reply, search loaded messages and check for new messages. Chat summaries require a local model and explicit opt-in.
- **AI controls.** In **Settings → AI**, assign a configured model to Search, then select the model for Writing. Each can be switched off independently. Summarise matching excerpts in Search or select up to 50 mail rows and choose **Home → Summarise**. Review the processing destination before continuing.

See the [desktop guide](https://github.com/avdebeer/lookout/blob/lookout-mail/docs/LOOKOUT.md#global-views) for account filtering, meeting permissions and AI limits. Global tabs use embedded web views. The separate message and draft integration still uses a browser.

Windows setup offers an optional local AI download. Read the [installation and privacy notes](https://github.com/avdebeer/lookout/blob/lookout-mail/docs/LOOKOUT.md#ai-and-privacy) before enabling it. Each desktop artifact includes a SHA256SUMS file for checking downloaded packages. Release signing and production approval are pending.

### Download a test build

Sign in to GitHub, select a run with a successful job for your platform in [preview builds](https://github.com/avdebeer/lookout/actions?query=branch%3Alookout-mail) and scroll to **Artifacts**. Download the ZIP for your platform and extract it first.

| Package | What to do |
| --- | --- |
| Windows | Run `LookoutMail-Setup-2.0.2.exe` from the extracted folder. |
| Linux | Choose the package for your distribution. |
| macOS (Intel x86_64) | Download `LookoutMail-macOS` and extract `LookoutMail-macOS.zip`. This preview uses ad hoc signing and is not notarized. |
| Nextcloud companion | Optional web app for Nextcloud administrators. The desktop connector works independently. |

Build artifacts expire. For newer packages, check [GitHub Actions](https://github.com/avdebeer/lookout/actions?query=branch%3Alookout-mail) and select a run with a successful job for your platform.

## Set up your workspace

1. Choose **Settings → Accounts → Add account** for each mailbox. For your own domain, choose **Another address → Manual setup** and select IMAP, JMAP or POP3.
2. Select **+** below the ribbon or open **Settings → Spaces**. Create a Space for each group and drag mailboxes into it. You can also choose **Settings → Accounts → a mailbox → Space**.
3. Select **Settings → Accounts → Nextcloud Account**. Enter your HTTPS server address, choose a Space, select **Sign in** and approve access in your browser. Repeat for each account. To move a connection, click the destination Space under its name in Accounts. Switch Spaces with the tabs below the ribbon.
4. Under **Settings → Accounts**, choose a mailbox and edit **Account Name**, or choose **Edit Account Name** on a Nextcloud connection. Select an individual mailbox in the sidebar to see its expandable Inbox folder tree above the shortcuts.
5. Open a message and choose **Nextcloud & AI**, or use the layers button in a draft.

## What you can do

| Area | Features |
| --- | --- |
| Mail | Compose, reply, forward, archive, snooze and print from the collapsible File, Home, View and Help ribbon. |
| Organisation | Filter the loaded inbox by Team, Calendar, Newsletters or Other. Use **+** beside Inbox Categories to edit filters or beside Tags to manage local tags. |
| Files | Save attachments, archive messages as EML, attach cloud files or insert a sharing link. |
| Contacts and calendars | Look up CardDAV contacts, create CalDAV events and tasks, and add Talk meeting links. |
| Collaboration | Share selected correspondence in Talk or create a Deck card from a message. |
| Optional AI | Summarise messages and prepare replies or support drafts for review. Hosted desktop providers are disabled by default. |

### Before using a real mailbox

- **POP3** requires UIDL support. Downloaded messages remain on the server. Local deletions, folders and flags stay on this device.
- **Retention** defaults to **Eternity** for new profiles. This removes the age limit. Older messages still need to download.
- **Windows storage** normally lives under `%APPDATA%\Lookout Mail`. The encrypted mail database alone is insufficient for recovery. Lookout does not automatically migrate Nimbra profiles.
- **Nextcloud** loads contacts and calendars on demand. See the [setup and privacy guide](https://github.com/avdebeer/lookout/blob/lookout-mail/docs/LOOKOUT.md) for authentication, transfer limits, local storage and AI configuration.

## Build from source

Install stable Rust 1.100 or later and the platform dependencies listed in the [desktop workflow](https://github.com/avdebeer/lookout/blob/lookout-mail/.github/workflows/lookout.yml). Clone the preview branch explicitly.

```sh
git clone --branch lookout-mail https://github.com/avdebeer/lookout.git
cd lookout
scripts/gpui-patch.sh sync
```

On Linux or macOS run `cargo run --locked`. On Windows apply the patch in Git Bash, then run `cargo run --locked --features vendored-openssl` in an MSVC development shell with NASM and Perl installed.

For packaging, use `scripts/bundle-linux.sh`, `scripts/bundle-macos.sh` or Inno Setup 6 on Windows. The [optional Nextcloud app](https://github.com/avdebeer/lookout/tree/lookout-mail/nextcloud/lookout) is packaged separately.

## Attribution and licence

Based on Nimbra 0.1.94 at [ea36866](https://github.com/nimbra-mail/desktop/commit/ea36866496da708d722e8dd3066c5eaa02efed17). Original work © Luan Gjokaj and contributors. Lookout Mail retains the [GNU GPL v3 or later](LICENSE), [app store permission](APP_STORE_EXCEPTION.md) and [earlier MIT licence history](docs/license-history/MIT-LICENSE.txt).

Lookout Mail changes began on 31 December 2026 and include desktop branding, packaging, update handling, Nextcloud integration, native POP3 and the ribbon. The preview uses nimbra-core v0.1.148. The [original README](https://github.com/avdebeer/lookout/blob/lookout-mail/docs/NIMBRA-UPSTREAM.md) and upstream translations describe Nimbra.

Please keep private correspondence, account details and sensitive diagnostic information out of public issues.
