# Lookout Mail 2.0.2 preview

## Function menu and ribbon

Choose **File → Accounts** to manage mail and Nextcloud. File also provides Spaces, labels and settings. **Home** groups message commands, the Nextcloud workspace and AI. **View** controls the layout, search and appearance. **Help** opens commands, shortcuts, diagnostics and app information. Use the arrows to page through commands in a smaller window. The upper chevron collapses the ribbon. Select any tab to expand it.

## Global views

The icons under the ribbon open desktop tabs. Select the same icon to return to its existing tab. Use × to close a view or hide a Space. The first Space stays open. Select the layers button to bring hidden Spaces back. The arrows cycle through tabs on narrow windows. Closing a tab discards its unsaved input. The mail sidebar makes room for the open view and returns with its previous settings when you select a Space.

The tabs use the embedded system view on Windows and macOS, and WPE WebKit on Linux. If that component is unavailable, the app shows an error in the tab. The message and draft workspace described below remains separate.

**All Accounts** includes accounts across Spaces. Clear it to select individual accounts. The name, server or email address, Space and colour identify each source. These views span Spaces by design. Use the regular Nextcloud workspace for a single Space. Close global tabs when finished, especially on shared computers.

Mail and Nextcloud accounts both appear in Calendar, Tasks and Contacts. Use **New local event**, **New local task** or **New local contact** to save entries in the selected mailbox’s encrypted device store. Edit or delete these rows directly. Local deletions are permanent. Back up local entries before clearing account data. IMAP and POP3 do not sync these records. Use Nextcloud for shared calendars and address books. Tasks also lists up to 200 flagged mail matches per account. Open the email to change its flag. Contacts includes saved mail correspondents, excluding automated addresses.

- **Calendar** shows an agenda and day, week, multiweek and month date ranges. The calendar uses the server's returned event components. Recurring series are not fully expanded. **Settings → Calendar → Auto Populate** is off by default. Reopen Calendar after changing it. When it is off, tick **Show mail invitations this session** to preview invitations manually. When enabled, the open, visible Calendar checks every five minutes for up to 50 recent indexed invitations per selected connected mailbox. It reads attachments up to 1 MiB, with an 8 MiB batch threshold per mailbox. It shows a preview without accepting the invitation or writing it into Nextcloud. The mailbox needs an available local index and connection. Open the original email to review meeting details.
- **Tasks & notes** filters by status and due date. Choose **Manage** in the relevant account to update a task or edit its notes. Calendar and task changes use the server revision. Refresh after editing. Personal events without guests or recurrence offer completion, snooze and reminder controls. Nextcloud client support for displaying alarms varies.
- **Contacts** reads address books. **Chat** lists Talk rooms and recent previews. Choose **Open Chat** to view history, search loaded messages and reply. The active conversation checks for updates every five seconds and refreshes its room list every 30 seconds. Use Shift+Enter for a new line. **Files** shows the root of each selected account. Use Manage for subfolders.
- **Unified search** queries available local mail indexes (up to 200 hits per account), calendars from the previous 30 through the next 365 days, tasks, contacts, Talk room names and latest previews, and file names and paths (up to 100 folders per account). It does not read arbitrary file contents or full chat history. **Suggest keywords** sends only your query. **Summarise results** uses the first 30 matching titles and excerpts, up to 450 characters each. Check the displayed source rows and any incomplete-results warning.

- **Manage** opens the selected account in another tab. Verify its identity before saving. Refresh global results to check for changes or revoked access. Results are held in page memory and are limited to 500 displayed rows.

### Meetings and invitations

1. In Calendar, choose **New event** beside the organiser’s account. Verify the server, calendar and local times.
2. Choose **Select contacts** and add people from that account’s address books. Choose Email, Chat or both. For Chat, verify each Nextcloud user ID before continuing. Additional typed addresses are for email delivery only.
3. Select **Create event** or **Create Talk meeting and event**. Private rooms require Talk IDs for all invitees. Enable guest access only if anyone with the link may join. Lookout creates a link for Talk. Use a Talk client for the actual call.
4. Review the recipients before confirming. Nextcloud Calendar must have working email delivery. Chat sends a separate direct message after the event is saved. If delivery fails, check Calendar and the room before retrying.

Edit the title and timing of single timed events you organise. Deletion uses the server revision and explicitly identifies a recurring series. Decline other organisers’ invitations instead of deleting their events. Check Nextcloud Calendar Trash for recovery. Email changes and cancellations depend on server scheduling. Chat notifications are sent on creation only. Existing Talk rooms remain when you delete an event.

### AI assignments

In **Settings → AI**, choose a provider and model, then **Assign to Search**. Search saves its own model and endpoint selection. Change the provider or model for Writing afterwards if desired. The two switches operate independently. Search supports local and API models. Command-line assistants are available only for mail. Verify the destination before each request. **Reset approvals** clears saved mail processing permissions and keeps credentials.

In Search, **Home → Summarise** and **Summarise results** use the same matching excerpts. **Automatic AI Summary** is off by default. Turning it on here or in Settings → AI requests a summary after a new search or an account filter change with matches. Local automatic requests skip the confirmation. External services require confirmation each time. Editing the query clears the previous results and summary.

Select one or more rows in a mailbox and choose **Home → Summarise**. Check the subjects and confirm the model before submitting. Lookout reads the selected message bodies, including visible messages in a conversation, from local storage or the connected mailbox. Attachments are excluded. Up to 50 rows are supported. Long conversations may be shortened to fit. This action uses Writing AI.

**Summarise Chat** requires Writing enabled with a local provider and offline model. It uses up to 50 loaded messages, limited to the most recent 5,800 characters. Review AI output before relying on it.

## First launch

Use a test account while evaluating this build. Lookout Mail uses its own desktop folders and does not migrate Nimbra data. Do not point either app at the other's store. The shared mail engine still has upstream naming and credential handling, so use a separate operating system test profile for side-by-side testing with real accounts. The preview does not include private Google or Microsoft OAuth client credentials. Use a supported IMAP account for initial testing.

## Accounts and Spaces

Start with **Settings → Accounts → Add account**. Repeat for each mailbox. For a custom domain choose Another address and Manual setup. The protocol selector offers IMAP, JMAP and POP3. Enter the provider's actual incoming host, outgoing SMTP host and username. Confirm the security mode and port with the provider. POP3 defaults to TLS on 995 or STLS on 110. A temporary IMAP authentication failure means the server could not complete login. Lookout preserves the form and skips SMTP on an incoming error. Retry later and ask the administrator to check the server authentication logs if it recurs.

1. Click **+** below the ribbon or open **Settings → Spaces**. Create named Spaces such as Personal and Business. Drag each mailbox into its Space, or choose **Settings → Accounts**, open a mailbox and use the **Space** dropdown. This dropdown appears once you have created Spaces.
2. Open **Settings → Accounts → Nextcloud Account**. Enter the HTTPS server root, including any installation subfolder. Choose the destination Space and click **Sign in**. Approve access in your browser and return to Lookout. Repeat for each account.
3. To move a Nextcloud account, open **Settings → Accounts** and click the destination Space under the account. A tick marks the current selection. If an account shows **Unassigned** after creating your first Space or deleting a Space, choose its destination here.
4. Switch Spaces with the tabs below the ribbon, even when the ribbon is collapsed. Save your work and reopen the Nextcloud workspace after switching Spaces or moving a connection.

**POP3 preview.** Use a test mailbox with UIDL support and password authentication. Mail downloads in batches of up to 50 on refresh and polling. Original messages remain on the server, including when deleted locally. Local flags, folders, drafts, labels and Sent copies do not synchronise through POP3. There is no server-side search. A POP3 response is limited to 128 MiB and a line to 1 MiB. This preview sends through authenticated SMTP using the account address. It does not support POP3 aliases, S/MIME or OpenPGP sending. Keep separate backups before removing an account or clearing its data.

### Account names

- For a mailbox, open **Settings → Accounts**, choose the address and edit **Account Name**. Lookout saves changes as you type. Clear the field to show the email address again.
- For Nextcloud, enter **Account Name** when connecting, or select **Edit Account Name** under a saved connection and choose **Save**. Clear the field to use the Nextcloud user ID. Reopen an existing Nextcloud workspace to refresh its title.

These names are local to Lookout. They do not change the sender name, address, sign-in details, server folders or Space assignment.

## Sidebar and local mail

Use **+** next to **Inbox Categories** to edit the four defaults or add filters for sender, exact sender domain, subject, message preview or attachments. Text matches ignore case. Categories can overlap. Other retains its original meaning of messages outside Team, Calendar and Newsletters. Rules are stored locally across Spaces in lookout-profiles.json. Avoid sensitive filter terms. Deleting a category leaves all messages intact.

**Settings → Sidebar** contains section visibility and mailbox controls. Expand or collapse Inbox Categories and Tags independently. The local label manager remains available from File. Hiding a section preserves its data.

Select a mailbox to see its account name above **Inbox**. Use the arrow beside Inbox to show or hide standard folders and the folders supplied by the account. Expand a parent folder to see its subfolders. The current folder and its parents stay visible when you collapse a branch. Shortcuts such as Snoozed and Reminders follow the tree. **All inboxes** keeps its combined view. POP3 folders are local.

Ordinary startup uses an empty mailbox until connected. Test fixtures require an explicit developer preview or a test build. Inbox categories filter the current inbox list. Calendar uses invitation metadata, Newsletters uses list or promotion signals, Team matches the account domain and Other holds the remainder. Open a message and choose **+** beside **Tags** or **File → Labels** to apply or remove a tag. Add, rename or delete tags there. Select a tag in the sidebar to filter the inbox, then select it again to clear the filter. Local labels remain separate from server folders and provider labels.

Windows installations normally use these locations. Paste a folder path into Win + R.

- `%APPDATA%\Lookout Mail` holds settings, local label names and assignments, Nextcloud profile metadata and account stores.
- `store-<account ID>\mail\mail.db` under this folder holds the SQLCipher mail database. Encrypted records beside it include the POP3 index and original messages. Windows holds encryption keys and credentials separately. Copying the database alone is not a backup.
- `%LOCALAPPDATA%\Lookout Mail\Cache` holds replaceable data such as pictures.
- Under **Settings → Privacy & Security**, Eternity sets no age limit for mail retention. New profiles and empty profiles with the previous default start there. Existing configured accounts retain their settings. Older mail still needs to download. The POP3 original-message store is independent of the database age window.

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

The workspace lists Nextcloud accounts for the active Space. Confirm the displayed server and identity before uploading. Use account resets the workspace, so save edits first. Contact suggestions use the most recent address-book sync for the current Space while it remains in memory. App passwords use the operating system credential store. **Disconnect** in **Settings → Accounts** attempts to revoke the selected authorisation and clears cached suggestions. Check Nextcloud personal security settings if revocation fails. The loopback workspace expires after 30 minutes of inactivity. Close browser tabs containing mail after use.

## Optional Nextcloud web app

The companion provides a workspace for manually entered text and selected files using your signed-in Nextcloud account. It cannot access the desktop inbox or local models. The manifest targets Nextcloud 30–35. Validate on staging first. This is an unsigned development app.

Extract the archive into your configured custom apps directory as `lookout/` and enable it with `php occ app:enable lookout` as the web server user. For a standard AIO installation with a writable custom_apps directory, run these commands from the archive directory after verifying the container name and that there is no existing lookout directory.

```sh
set -e
docker exec nextcloud-aio-nextcloud test ! -e /var/www/html/custom_apps/lookout
docker exec -i -u www-data nextcloud-aio-nextcloud tar -xzf - -C /var/www/html/custom_apps < Lookout-Nextcloud-2.0.2.tar.gz
docker exec -u www-data nextcloud-aio-nextcloud php occ app:enable lookout
```

Open Lookout Mail in the app menu. Disable with `php occ app:disable lookout` in the same container as www-data. Disabling the companion leaves created objects and desktop authorisations in place. Enable the relevant Nextcloud apps and check user permissions separately.

## Working with mail

- **Files** browses personal and shared folders. Save a selected source, archive the message as EML or archive it with attachments in a new folder. Uploads refuse overwrites. Partial operations can leave files behind. From a draft, attach an existing cloud file or create a public link and insert it. Check expiry and password before creating a link. Send passwords separately. Use Request files for an upload-only folder link and Manage links to revoke access. Desktop transfers are buffered up to 128 MiB per request. The original mail attachment limit still applies. The file picker offers cloud sharing above 20 MiB. Set `LOOKOUT_SHARE_MIB` from 1 to 128 to adjust it.
- **Contacts** reads CardDAV books, including shared books, into desktop suggestions on demand. Create from the sender or edit a contact, including JPEG/PNG photos. Groups use vCard categories. Review group recipients in To since they will see each other.
- **Calendar and Tasks** load CalDAV collections on demand. Create an event, include a Talk link or make a task with a due date and reminder. Respond to invitations already in the calendar matching your primary email. To import a single incoming meeting request addressed to your primary email, select the .ics source under message details, choose a calendar, verify the organiser and use Import selected .ics. Imports strip event alarms and attachments. Task assignment uses an attendee email. Delivery, scheduling and notifications depend on server support. Refresh to see changes. There is no continuous background sync.
- **Talk and Deck** use Nextcloud user IDs. Review quoted correspondence before sharing it. Public meetings are accessible by link. Create a card before adding an attachment. Message references resolve on a desktop with a registered Lookout handler and access to the original mail.
- **Billing** is optional. Set `LOOKOUT_FOSSBILLING_URL` to the HTTPS installation root and `LOOKOUT_FOSSBILLING_KEY` to a dedicated API key. A confirmed sender lookup can add the customer reference to a task or Deck draft. It does not modify billing records.

<a id="privacy"></a>

## AI and privacy

Windows setup offers an unchecked **Local AI** task. It uses Windows Package Manager to install Ollama for the current user when missing, then downloads qwen2.5:1.5b (about 1 GB plus the engine). Review any prompts. Silent upgrades skip setup. The helper checks the local listener and the model ID prefix. It sets OLLAMA_NO_CLOUD only for processes it starts. Existing Ollama services retain their own configuration. No account data is required for setup.

If Windows blocks scripts, keep the system policy intact. Install the runtime separately from its official source or continue with AI off. Test with synthetic text while disconnected before handling mail. Enable writing assistance separately under Settings → AI, choose Local and select the installed model. The desktop Nextcloud workspace suggests qwen2.5:1.5b on Ollama port 11434. LocalAI uses port 8080 and LM Studio uses port 1234.

External services show a red warning and an information control. Nextcloud Assistant may delegate requests to a third party. A loopback endpoint can also proxy external requests. The application cannot verify the full route. Verify who operates these endpoints and whether they forward data. Nextcloud Assistant requires a configured core:text2text provider. It is the only AI option in the web app. Ask the administrator where requests are processed.

For hosted desktop models, set `LOOKOUT_AI_ALLOW` to a comma-separated subset of `OpenAI,Gemini,Claude,Mistral,Groq,NVIDIA`. Supply each selected key through the process environment as `LOOKOUT_OPENAI_KEY`, `LOOKOUT_GEMINI_KEY`, `LOOKOUT_CLAUDE_KEY`, `LOOKOUT_MISTRAL_KEY`, `LOOKOUT_GROQ_KEY` or `LOOKOUT_NVIDIA_KEY`. Restart and enter a model ID supported by that account. Use managed secrets. This is local configuration, not a centrally enforced policy. Never commit credentials.

Review input, preferences and destination before generating. The provider receives the prompt and selected text, excluding attachment bytes. Paste extracted invoice text for analysis. No PDF OCR is included. Check amounts, dates and recipients yourself. Results can be edited, copied, inserted into an open draft, used to prepare tasks or Deck cards, or reviewed as a suggested filing folder. Support requests remain editable drafts. Task, card and filing actions are hidden for this output. There is no CortenDesk ticket submission. No AI result is automatically sent or filed.

## Verification

Run the connector tests in the desktop workflow and `CHROMIUM=/path/to/chrome python tests-lookout/workspace.py` with Playwright installed. Browser fixtures simulate server and model responses. On a test instance, check login, upload/download byte equality, link revocation, CardDAV conflict handling, RSVP delivery, task completion, private Talk and Deck permissions, AI output and disconnect before rollout. Use non-sensitive test records. The bundled [ical.js 2.2.1](https://github.com/kewisch/ical.js/tree/v2.2.1) distribution is covered by ICAL-LICENSE.

## Maintainer notes

Use the Lookout Mail desktop workflow in Actions. Forks may require enabling Actions. The build jobs run on GitHub-hosted runners and have read-only repository permissions. They create test artifacts without publishing releases. The previous upstream workflows are archived under docs/upstream-workflows. Upstream publishing, repository management and signing scripts outside the active build path have not been ported. Do not use them to release Lookout Mail.

Manual update checks open the fork's Releases page. Automatic installation is disabled. Before enabling it, replace upstream signing identities and test update manifests, installer signatures and rollback for every platform. Review OAuth registrations, credential namespaces, privacy disclosures and desktop signing before distributing a production build.
