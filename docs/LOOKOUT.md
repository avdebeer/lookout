# Lookout Mail 1.0.0 preview

## First launch

Use a test account while evaluating this build. Lookout Mail uses its own desktop folders and does not migrate Nimbra data. Do not point either app at the other's store. The shared mail engine still has upstream naming and credential handling, so use a separate operating system test profile for side-by-side testing with real accounts. The preview does not include private Google or Microsoft OAuth client credentials. Use a supported IMAP account for initial testing.

## Nextcloud

The two options below work independently. Example for PowerShell in the folder containing the executable, with a synced directory you have already created and a server URL you control.

```powershell
$env:LOOKOUT_NEXTCLOUD_FOLDER = "$HOME\Nextcloud\Mail"
$env:LOOKOUT_NEXTCLOUD_URL = "https://cloud.example.org/nextcloud"
.\lookout-mail.exe
```

For Linux, with the application on your path, use the following.

```sh
LOOKOUT_NEXTCLOUD_FOLDER="$HOME/Nextcloud/Mail" \
LOOKOUT_NEXTCLOUD_URL="https://cloud.example.org/nextcloud" lookout-mail
```

On macOS set the same variables before launching the binary inside the app bundle. Fully quit the app before changing the environment.

- The folder must be absolute and already exist. It seeds the save dialog when there is no saved preference. A saved choice takes precedence. To change it later use Settings → General.
- The Nextcloud client handles transfer and conflicts. Confirm sync in Nextcloud before relying on the remote copy. Lookout Mail cannot tell whether a folder is actually synced.
- The Files button appears under Settings → About when a valid HTTPS server is set. Include the deployment subdirectory if applicable. Omit credentials, query parameters, fragments and the Files page itself.
- The connector also works without the sync client or either environment variable.

## Desktop connector

From a message choose **Nextcloud & AI**, or open the layers button in a draft. A workspace opens on the local loopback address in your default browser. Use only a trusted browser profile. Approve Login Flow v2 on the intended Nextcloud site, including any SSO step, then return to the workspace. The reverse proxy must advertise the same HTTPS host and installation path. Lookout does not follow service redirects.

The desktop process holds one shared Nextcloud session across mailboxes. Disconnect before switching identities. The app password stays in process memory. Disconnect attempts to revoke it and clears the contact cache. Quitting discards the local password and may leave a server token behind. Remove unused authorisations in Nextcloud personal security settings. The local workspace expires after 30 minutes of inactivity. Close tabs containing mail after use. To reopen, launch from the message or draft again.

## Optional Nextcloud web app

The companion provides a workspace for manually entered text and selected files using your signed-in Nextcloud account. It cannot access the desktop inbox or local models. The manifest targets Nextcloud 30–35. Validate on staging first. This is an unsigned development app.

Extract the archive into your configured custom apps directory as `lookout/` and enable it with `php occ app:enable lookout` as the web server user. For a standard AIO installation with a writable custom_apps directory, run these commands from the archive directory after verifying the container name and that there is no existing lookout directory.

```sh
set -e
docker exec nextcloud-aio-nextcloud test ! -e /var/www/html/custom_apps/lookout
docker exec -i -u www-data nextcloud-aio-nextcloud tar -xzf - -C /var/www/html/custom_apps < Lookout-Nextcloud-1.1.0.tar.gz
docker exec -u www-data nextcloud-aio-nextcloud php occ app:enable lookout
```

Open Lookout Mail in the app menu. Disable with `php occ app:disable lookout` in the same container as www-data. Disabling the companion leaves created objects and desktop authorisations in place. Enable the relevant Nextcloud apps and check user permissions separately.

## Working with mail

- **Files** browses personal and shared folders. Save a selected source, archive the message as EML or archive it with attachments in a new folder. Uploads refuse overwrites. Partial operations can leave files behind. From a draft, attach an existing cloud file or create a public link and insert it. Check expiry and password before creating a link. Send passwords separately. Use Request files for an upload-only folder link and Manage links to revoke access. Desktop transfers are buffered up to 128 MiB per request. The original mail attachment limit still applies. The file picker offers cloud sharing above 20 MiB. Set `LOOKOUT_SHARE_MIB` from 1 to 128 to adjust it.
- **Contacts** reads CardDAV books, including shared books, into desktop suggestions on demand. Create from the sender or edit a contact, including JPEG/PNG photos. Groups use vCard categories. Review group recipients in To since they will see each other.
- **Calendar and Tasks** load CalDAV collections on demand. Create an event, include a Talk link or make a task with a due date and reminder. Respond to invitations already in the calendar matching your primary email. To import a single incoming meeting request addressed to your primary email, select the .ics source under message details, choose a calendar, verify the organiser and use Import selected .ics. Imports strip event alarms and attachments. Task assignment uses an attendee email. Delivery, scheduling and notifications depend on server support. Refresh to see changes. There is no continuous background sync.
- **Talk and Deck** use Nextcloud user IDs. Review quoted correspondence before sharing it. Public meetings are accessible by link. Create a card before adding an attachment. Message references resolve on a desktop with a registered Lookout handler and access to the original mail.
- **Billing** is optional. Set `LOOKOUT_FOSSBILLING_URL` to the HTTPS installation root and `LOOKOUT_FOSSBILLING_KEY` to a dedicated API key. A confirmed sender lookup can add the customer reference to a task or Deck draft. It does not modify billing records.

## AI and privacy

Desktop defaults to Ollama on 127.0.0.1 port 11434 with model llama3.2. Install a local model separately and enter its exact ID. LocalAI uses port 8080. Verify who operates these endpoints and whether they forward data. Nextcloud Assistant requires a configured core:text2text provider. It is the only AI option in the web app. Ask the administrator where requests are processed.

For hosted desktop models, set `LOOKOUT_AI_ALLOW` to a comma-separated subset of `OpenAI,Gemini,Claude,Mistral,Groq,NVIDIA`. Supply each selected key through the process environment as `LOOKOUT_OPENAI_KEY`, `LOOKOUT_GEMINI_KEY`, `LOOKOUT_CLAUDE_KEY`, `LOOKOUT_MISTRAL_KEY`, `LOOKOUT_GROQ_KEY` or `LOOKOUT_NVIDIA_KEY`. Restart and enter a model ID supported by that account. Use managed secrets. This is local configuration, not a centrally enforced policy. Never commit credentials.

Review input, preferences and destination before generating. The provider receives the prompt and selected text, excluding attachment bytes. Paste extracted invoice text for analysis. No PDF OCR is included. Check amounts, dates and recipients yourself. Results can be edited, copied, inserted into an open draft, used to prepare tasks or Deck cards, or reviewed as a suggested filing folder. Support requests remain editable drafts. Task, card and filing actions are hidden for this output. There is no CortenDesk ticket submission. No AI result is automatically sent or filed.

## Verification

Run the connector tests in the desktop workflow and `CHROMIUM=/path/to/chrome python tests-lookout/workspace.py` with Playwright installed. Browser fixtures simulate server and model responses. On a test instance, check login, upload/download byte equality, link revocation, CardDAV conflict handling, RSVP delivery, task completion, private Talk and Deck permissions, AI output and disconnect before rollout. Use non-sensitive test records. The bundled [ical.js 2.2.1](https://github.com/kewisch/ical.js/tree/v2.2.1) distribution is covered by ICAL-LICENSE.

## Maintainer notes

Use the Lookout Mail desktop workflow in Actions. Forks may require enabling Actions. The build jobs run on GitHub-hosted runners and have read-only repository permissions. They create test artifacts without publishing releases. The previous upstream workflows are archived under docs/upstream-workflows. Upstream publishing, repository management and signing scripts outside the active build path have not been ported. Do not use them to release Lookout Mail.

Manual update checks open the fork's Releases page. Automatic installation is disabled. Before enabling it, replace upstream signing identities and test update manifests, installer signatures and rollback for every platform. Review OAuth registrations, credential namespaces, privacy disclosures and desktop signing before distributing a production build.
