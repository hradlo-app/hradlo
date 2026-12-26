; The installer for Windows, made by Inno Setup, see build_windows.sh. It needs no
; administrator, so the application can also update itself. Data of the user are elsewhere
; and stay after uninstalling.

[Setup]
AppId={{6E0B5B0E-5A5B-4C0E-9A57-0C4C2F2D7B11}
AppName=Hradlo
AppVersion={#Version}
AppVerName=Hradlo {#Version}
AppPublisher=Hradlo
AppPublisherURL=https://github.com/hradlo-app/hradlo
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={autopf}\Hradlo
DisableProgramGroupPage=yes
WizardStyle=modern
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\Hradlo.exe
CloseApplications=yes
RestartApplications=no
Compression=lzma2
SolidCompression=yes
OutputDir=..\target
OutputBaseFilename=Hradlo-Setup

[Languages]
; named like the languages of the application
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "cs"; MessagesFile: "compiler:Languages\Czech.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
Type: filesandordirs; Name: "{app}\decoders"
; data of the pages, until version 0.2.1
Type: filesandordirs; Name: "{app}\Hradlo.exe.WebView2"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Hradlo\WebView2"

[Files]
Source: "..\target\windows\Hradlo\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Hradlo"; Filename: "{app}\Hradlo.exe"
Name: "{autodesktop}\Hradlo"; Filename: "{app}\Hradlo.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Hradlo.exe"; Description: "{cm:LaunchProgram,Hradlo}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\Hradlo.exe"; Flags: nowait; Check: IsUpdate

[Code]
{ src/updates.rs starts the installer with /START=1 and ends the application }
function IsUpdate: Boolean;
begin
  Result := ExpandConstant('{param:START|0}') = '1';
end;

function InitializeSetup: Boolean;
begin
  if IsUpdate then
    Sleep(1500);
  Result := True;
end;
