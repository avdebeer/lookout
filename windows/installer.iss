; Lookout Mail's Windows installer (Inno Setup 6). CI builds it after the release build:
;
;   ISCC /DAppVersion=0.1.26 /DSourceDir=<folder with lookout-mail.exe and the WebView2 setup> windows\installer.iss
;
; It installs for the signed-in user only, in %LOCALAPPDATA%\Programs\Lookout Mail: no
; administrator password, and an update can run it again quietly (/VERYSILENT, and
; /RELAUNCH=1 to open Lookout Mail after). Mail and settings live elsewhere (%APPDATA%\Lookout Mail)
; and stay when Lookout Mail is uninstalled.

#ifndef AppVersion
  #error Pass the version: /DAppVersion=x.y.z
#endif
#ifndef SourceDir
  #error Pass the folder with lookout-mail.exe: /DSourceDir=...
#endif

[Setup]
; Never change: Windows knows the installed Lookout Mail by it (updates, uninstall).
AppId={{9F71D53F-14FE-4F21-9577-98AA92696820}
AppName=Lookout Mail
AppVersion={#AppVersion}
AppVerName=Lookout Mail {#AppVersion}
AppPublisher=Bear Metal Software
AppPublisherURL=https://www.BearMetalSoftware.com
AppSupportURL=https://github.com/avdebeer/lookout
VersionInfoVersion={#AppVersion}
VersionInfoProductName=Lookout Mail
VersionInfoDescription=Lookout Mail Setup
; This user only: no UAC prompt, installed under %LOCALAPPDATA%\Programs.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Lookout Mail
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\assets\windows\lookout-mail.ico
UninstallDisplayIcon={app}\lookout-mail.exe
UninstallDisplayName=Lookout Mail
OutputDir=..\target\installer
OutputBaseFilename=LookoutMail-Setup-{#AppVersion}
Compression=lzma2/max
SolidCompression=yes
; A running Lookout Mail is asked to quit before its files are replaced (it quits on close).
CloseApplications=yes
RestartApplications=no
; Tells Windows the mail app registration below changed, so Default apps lists Lookout Mail.
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "localai"; Description: "Install Ollama and download Qwen 2.5 1.5B for local AI (optional, model ~1 GB)"; GroupDescription: "Local AI"; Flags: unchecked checkedonce
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "setup-local-ai.ps1"; DestDir: "{tmp}"; Tasks: localai; Flags: deleteafterinstall
Source: "{#SourceDir}\lookout-mail.exe"; DestDir: "{app}"; Flags: ignoreversion
; The assistants' helper (src/bin/lookout-mail-mcp.rs), started by assistants from here.
Source: "{#SourceDir}\lookout-mail-mcp.exe"; DestDir: "{app}"; Flags: ignoreversion
; Microsoft's WebView2 installer, run only on a PC without WebView2 (a few Windows 10s).
Source: "{#SourceDir}\MicrosoftEdgeWebview2Setup.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: NeedsWebView2

[Icons]
; The id Windows knows Lookout Mail's toasts and taskbar button by (src/notify_windows.rs).
Name: "{autoprograms}\Lookout Mail"; Filename: "{app}\lookout-mail.exe"; AppUserModelID: "io.github.avdebeer.lookout"
Name: "{autodesktop}\Lookout Mail"; Filename: "{app}\lookout-mail.exe"; AppUserModelID: "io.github.avdebeer.lookout"; Tasks: desktopicon

[Registry]
; Lookout Mail writes these itself at start (its toasts' name and icon, and the lookout-mail: link a
; toast opens); listed here so uninstalling takes them away.
Root: HKCU; Subkey: "Software\Classes\lookout-mail"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\io.github.avdebeer.lookout"; Flags: uninsdeletekey
; The COM class Windows calls with a toast click (ACTIVATOR in src/notify_windows.rs).
Root: HKCU; Subkey: "Software\Classes\CLSID\{{2451AF37-37C8-42C3-932B-C789A87771ED}"; Flags: uninsdeletekey
; Lookout Mail as a mail app for mailto: links (src/mail_app_windows.rs), for this user like the
; rest. Windows then offers it in Settings › Apps › Default apps; only the user can choose
; it there (Settings › General › Default mail app opens that page). It is never made the
; default here. The ProgID starts Lookout Mail with the link, which hands it to a running Lookout Mail
; (src/one_instance.rs).
Root: HKCU; Subkey: "Software\Classes\LookoutMail.Url.mailto"; ValueType: string; ValueName: ""; ValueData: "URL:MailTo Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\LookoutMail.Url.mailto"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\LookoutMail.Url.mailto"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "Lookout Mail email link"
Root: HKCU; Subkey: "Software\Classes\LookoutMail.Url.mailto\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\lookout-mail.exe"",0"
Root: HKCU; Subkey: "Software\Classes\LookoutMail.Url.mailto\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\lookout-mail.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Clients\Mail\Lookout Mail"; ValueType: string; ValueName: ""; ValueData: "Lookout Mail"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Clients\Mail\Lookout Mail\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Lookout Mail"
Root: HKCU; Subkey: "Software\Clients\Mail\Lookout Mail\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "A calm, fast email client."
Root: HKCU; Subkey: "Software\Clients\Mail\Lookout Mail\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\lookout-mail.exe"",0"
Root: HKCU; Subkey: "Software\Clients\Mail\Lookout Mail\Capabilities\URLAssociations"; ValueType: string; ValueName: "mailto"; ValueData: "LookoutMail.Url.mailto"
Root: HKCU; Subkey: "Software\Clients\Mail\Lookout Mail\Capabilities\FileAssociations"; ValueType: string; ValueName: ".eml"; ValueData: "LookoutMail.eml"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Lookout Mail"; ValueData: "Software\Clients\Mail\Lookout Mail\Capabilities"; Flags: uninsdeletevalue
; Lookout Mail in Open with for .eml files (src/eml_files.rs), which open in a window of their own.
; Never made their default here: the app they open with stays the user's choice.
Root: HKCU; Subkey: "Software\Classes\LookoutMail.eml"; ValueType: string; ValueName: ""; ValueData: "Email message"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\LookoutMail.eml\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\lookout-mail.exe"",0"
Root: HKCU; Subkey: "Software\Classes\LookoutMail.eml\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\lookout-mail.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\.eml\OpenWithProgids"; ValueType: none; ValueName: "LookoutMail.eml"; Flags: uninsdeletevalue

[Run]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -File ""{tmp}\setup-local-ai.ps1"""; Tasks: localai; StatusMsg: "Setting up optional local AI..."; Flags: skipifsilent waituntilterminated runasoriginaluser
Filename: "{tmp}\MicrosoftEdgeWebview2Setup.exe"; Parameters: "/silent /install"; StatusMsg: "Installing Microsoft Edge WebView2..."; Check: NeedsWebView2; Flags: waituntilterminated
Filename: "{app}\lookout-mail.exe"; Description: "Open Lookout Mail"; Flags: nowait postinstall skipifsilent
; An update Lookout Mail runs quietly once it has quit (src/update_windows.rs): /RELAUNCH=1 when
; the person asked to restart into the new version.
Filename: "{app}\lookout-mail.exe"; Flags: nowait; Check: RelaunchAsked

[Code]
// Emails and the message editor are drawn by WebView2. Windows 11 has it; it is looked
// up where its installer records it, for the machine and for this user.
const
  WebView2Key = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function HasWebView2(Root: Integer; Key: String): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

function RelaunchAsked: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

function NeedsWebView2: Boolean;
begin
  Result := not (HasWebView2(HKLM, 'SOFTWARE\WOW6432Node\' + WebView2Key)
    or HasWebView2(HKLM, 'SOFTWARE\' + WebView2Key)
    or HasWebView2(HKCU, 'Software\' + WebView2Key));
end;

// Open at login (Settings › General) is Lookout Mail's own value in the user's Run key
// (src/system.rs): uninstalling takes it away, so Windows doesn't try to start a Lookout Mail
// that is gone.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Lookout Mail');
end;
