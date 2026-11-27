#ifndef AppVersion
  #define AppVersion "0.3.0"
#endif

[Setup]
AppId={{8B5E2D5C-7F0A-4B7E-9C57-3E1A6D2F9B41}
AppName=RUSTERA Browser
AppVersion={#AppVersion}
AppPublisher=RUSTERA
DefaultDirName={autopf}\RUSTERA Browser
DefaultGroupName=RUSTERA Browser
DisableProgramGroupPage=yes
; Installs for the current user without administrator rights; all users is optional.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist\out
OutputBaseFilename=RUSTERA_Browser_Setup
UninstallDisplayIcon={app}\RUSTERA.Browser.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
ru.NoWebView=Не найден Microsoft Edge WebView2 Runtime. Браузер не запустится без него.%n%nОткрыть страницу загрузки Microsoft?
en.NoWebView=Microsoft Edge WebView2 Runtime was not found. The browser cannot start without it.%n%nOpen the Microsoft download page?

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\dist\app\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\RUSTERA Browser"; Filename: "{app}\RUSTERA.Browser.exe"
Name: "{autodesktop}\RUSTERA Browser"; Filename: "{app}\RUSTERA.Browser.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\RUSTERA.Browser.exe"; Description: "{cm:LaunchProgram,RUSTERA Browser}"; Flags: nowait postinstall skipifsilent

[Code]
function HasRuntime(Root: Integer; Key: String): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Client: String;
  Code: Integer;
begin
  if CurStep <> ssPostInstall then exit;
  Client := 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  if HasRuntime(HKLM32, 'SOFTWARE\' + Client) or HasRuntime(HKCU, 'Software\' + Client) then exit;
  if SuppressibleMsgBox(CustomMessage('NoWebView'), mbConfirmation, MB_YESNO, IDNO) = IDYES then
    ShellExec('open', 'https://developer.microsoft.com/microsoft-edge/webview2/', '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;
