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
- No change is required to AIO, Keycloak, NPMplus or the mail server for this preview. Authentication in the browser follows your Nextcloud configuration.
- The Rust endpoint builder prepares Login Flow v2, WebDAV and sharing URLs for future use. It makes no network requests.

## Privacy

A synced folder may upload saved files to the configured server and make them available to other users with access to that folder. Verify sharing permissions first. Configure the server only through trusted local settings. The browser receives your configured Files address only when you click the shortcut. No Nextcloud secret is required by Lookout Mail. The mail engine communicates with configured providers. Upstream help and theme links may still open Nimbra websites. The preview workflow supplies no analytics key. Diagnostics drafts have no default recipient. Review them before choosing a recipient.

## Maintainer notes

Use the Lookout Mail desktop workflow in Actions. Forks may require enabling Actions. The build jobs run on GitHub-hosted runners and have read-only repository permissions. They create test artifacts without publishing releases. The previous upstream workflows are archived under docs/upstream-workflows. Upstream publishing, repository management and signing scripts outside the active build path have not been ported. Do not use them to release Lookout Mail.

Manual update checks open the fork's Releases page. Automatic installation is disabled. Before enabling it, replace upstream signing identities and test update manifests, installer signatures and rollback for every platform. Review OAuth registrations, credential namespaces, privacy disclosures and desktop signing before distributing a production build.
