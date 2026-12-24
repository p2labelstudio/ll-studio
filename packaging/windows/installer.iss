; The Windows installer (Inno Setup 6), for people and for winget:
;   iscc /DEdition=community /DAppVersion=0.13.0 /DSource=C:\folder\with\the\app packaging\windows\installer.iss
; It installs for the person who runs it, without administrator rights, so the app can go on
; updating itself. Labels, printers and settings are elsewhere and stay when it is removed.

#if Edition == "official"
  #define Id "LLStudio"
  #define Name "LL Studio"
#else
  #define Id "LLStudioCommunity"
  #define Name "LL Studio Community"
#endif
#define Exe "LL Studio.exe"

[Setup]
; The app looks for these ids (INSTALLER_IDS in src/update.rs). Never change them: Windows would
; list the next version as a second program.
AppId={#Id}
AppName={#Name}
AppVersion={#AppVersion}
AppVerName={#Name}
AppPublisher=P2Label
AppPublisherURL=https://p2label.com
AppSupportURL=https://p2label.com/contact
AppUpdatesURL=https://p2label.com/changelog
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\{#Name}
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; An open app is never closed by the installer: it may hold a label that is not saved.
CloseApplications=no
OutputBaseFilename=LL-Studio-Setup
SetupIconFile=..\..\assets\app-icon.ico
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName={#Name}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes

[Tasks]
Name: desktopicon; Description: "Put an icon on the desktop"; Flags: unchecked

[Files]
Source: "{#Source}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#Exe}"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\{#Exe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Exe}"; Description: "Open {#Name}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; What the app's own updater may have left next to it.
Type: filesandordirs; Name: "{app}\.ll-studio-update"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunName = 'LL Studio';

{ Windows does not let anyone write to a program that is running. }
function IsOpen: Boolean;
var
  Exe: String;
begin
  Exe := ExpandConstant('{app}\{#Exe}');
  Result := FileExists(Exe) and not SaveStringToFile(Exe, '', True);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if IsOpen then
    Result := '{#Name} is open. Close it first, also from the tray next to the clock, then try again.';
end;

function InitializeUninstall: Boolean;
begin
  Result := not IsOpen;
  if not Result then
    SuppressibleMsgBox('{#Name} is open. Close it first, also from the tray next to the clock, then try again.', mbError, MB_OK, IDOK);
end;

{ "Start with Windows" is set by the app. It goes with the app, unless it starts another copy. }
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Command: String;
begin
  if (Step = usPostUninstall) and RegQueryStringValue(HKCU, RunKey, RunName, Command)
    and (Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Command)) > 0) then
    RegDeleteValue(HKCU, RunKey, RunName);
end;
