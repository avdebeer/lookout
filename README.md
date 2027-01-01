<p align="center"><img src="assets/LookoutMail.png" alt="Lookout Mail lighthouse" width="120"></p>

# Lookout Mail

A desktop email client for Windows, Linux and macOS based on [Nimbra](https://github.com/nimbra-mail/desktop). This development preview connects messages and drafts to Nextcloud Files, Contacts, Calendar, Tasks, Talk, Deck and optional AI providers.

See the [development roadmap](docs/ROADMAP.md) for current priorities, Thunderbird migration and validation milestones.

## Try the Nextcloud integration

Create your Spaces under **Settings → Spaces**. Add IMAP, JMAP and POP3 mailboxes under **Settings → Accounts**, then use **Nextcloud accounts & Spaces** there to connect each Nextcloud identity. Open **Nextcloud & AI** on a message or use the layers button in a draft. Enter your HTTPS Nextcloud address and approve the connection in your browser. The optional [Nextcloud companion](nextcloud/lookout) runs inside Nextcloud with your existing session. The desktop connector works independently.

See [installation, AI configuration and limitations](docs/LOOKOUT.md) before testing. Start with non-sensitive mail and a private test folder. Hosted AI providers are disabled by default on desktop.

## Build the preview

Start from a Git checkout and install stable Rust 1.100 or later. Use the [desktop workflow](.github/workflows/lookout.yml) for platform dependencies. From Git Bash or a Unix shell run the following.

```sh
scripts/gpui-patch.sh sync
cargo run --locked
```

On Windows use an MSVC development shell with NASM and Perl, run the patch script in Git Bash, then run `cargo run --locked --features vendored-openssl`. For Linux use `scripts/bundle-linux.sh` and for macOS use `scripts/bundle-macos.sh`. Windows packaging uses Inno Setup 6. Workflow artifacts are previews for testing. This project does not publish them automatically.

## Attribution

Forked from Nimbra 0.1.94 at [ea36866](https://github.com/nimbra-mail/desktop/commit/ea36866496da708d722e8dd3066c5eaa02efed17). Original work © Luan Gjokaj and contributors. This independent fork retains the upstream [GPL v3 or later licence](LICENSE), [app store permission](APP_STORE_EXCEPTION.md) and licence history. Source changes made on 31 December 2026 include desktop branding, packaging, update handling and the initial Nextcloud integration. The original mail engine remains pinned to nimbra-core v0.1.148.

The archived [upstream README](docs/NIMBRA-UPSTREAM.md) and earlier documentation describe Nimbra. Follow the Lookout Mail workflow for this fork. Please avoid publishing private mail, account details or diagnostics in public issues.
