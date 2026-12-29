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

[CustomMessages]
en.InstallingWebView=Installing Microsoft Edge WebView2...
cs.InstallingWebView=Instaluje se Microsoft Edge WebView2...
de.InstallingWebView=Microsoft Edge WebView2 wird installiert...
en.NoWebView=Microsoft Edge WebView2 could not be installed. Without it, Hradlo does not open its window. Install it from this page, then start Hradlo:
cs.NoWebView=Microsoft Edge WebView2 se nepodařilo nainstalovat. Hradlo bez něj neotevře okno. Nainstalujte ho z této stránky a potom spusťte Hradlo:
de.NoWebView=Microsoft Edge WebView2 konnte nicht installiert werden. Ohne WebView2 öffnet Hradlo kein Fenster. Installieren Sie es von dieser Seite und starten Sie dann Hradlo:

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
Type: filesandordirs; Name: "{app}\decoders"
; data of the pages, until version 0.2.1
Type: filesandordirs; Name: "{app}\Hradlo.exe.WebView2"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Hradlo\WebView2"

[Files]
; only for computers without WebView2, see InstallWebView
Source: "..\target\windows\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy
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

{ Where Microsoft says to look for WebView2: installed for all users or only for this one }
function HasWebView: Boolean;
var
  Key, Version: String;
begin
  Key := 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  Result := RegQueryStringValue(HKLM32, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
  if not Result then
    Result := RegQueryStringValue(HKCU, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

{ The window of the application is drawn by WebView2. Windows 11 has it, older ones may not.
  It stays after uninstalling, because other applications use it too. }
procedure InstallWebView;
var
  Code: Integer;
begin
  WizardForm.StatusLabel.Caption := CustomMessage('InstallingWebView');
  try
    ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
    if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install', '', SW_SHOW, ewWaitUntilTerminated, Code) then
      Log('WebView2: ' + SysErrorMessage(Code))
    else
      Log(Format('WebView2: the installer ended with %d', [Code]));
  except
    Log('WebView2: ' + GetExceptionMessage);
  end;
  if not HasWebView then
    SuppressibleMsgBox(CustomMessage('NoWebView') + #13#10#13#10 + 'https://developer.microsoft.com/microsoft-edge/webview2/', mbError, MB_OK, IDOK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and not HasWebView then
    InstallWebView;
end;

function InitializeSetup: Boolean;
begin
  if IsUpdate then
    Sleep(1500);
  Result := True;
end;
