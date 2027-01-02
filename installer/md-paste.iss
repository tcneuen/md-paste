; Per-user installer: no admin rights needed.
; Build: ISCC /DAppVersion=1.2.3 installer\md-paste.iss

#ifndef AppVersion
  #error Pass the version with /DAppVersion=x.y.z
#endif

#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
#define ApprovedKey "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

[Setup]
; Never change AppId: upgrades and uninstall depend on it.
AppId=md-paste
AppName=md-paste
AppVersion={#AppVersion}
AppPublisher=Tyler Neuenschwander
AppPublisherURL=https://github.com/tcneuen/md-paste
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={autopf}\md-paste
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
CloseApplications=no
SetupIconFile=md-paste.ico
UninstallDisplayIcon={app}\md-paste.exe
WizardStyle=modern
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=md-paste-{#AppVersion}-windows-x64-setup

[Tasks]
; Only offered the first time, so an upgrade keeps the choice made in the tray.
Name: startup; Description: "Start md-paste when I sign in"; Check: IsFirstInstall

[Files]
Source: "..\target\release\md-paste.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\md-paste"; Filename: "{app}\md-paste.exe"

[Registry]
; Same value the tray's "Start at login" writes, so the two stay in step.
Root: HKCU; Subkey: "{#RunKey}"; ValueType: string; ValueName: "md-paste"; ValueData: """{app}\md-paste.exe"""; Tasks: startup
Root: HKCU; Subkey: "{#ApprovedKey}"; ValueType: none; ValueName: "md-paste"; Flags: deletevalue; Tasks: startup
; Created by the app itself; removed on uninstall.
Root: HKCU; Subkey: "{#RunKey}"; ValueType: none; ValueName: "md-paste"; Flags: uninsdeletevalue dontcreatekey
Root: HKCU; Subkey: "{#ApprovedKey}"; ValueType: none; ValueName: "md-paste"; Flags: uninsdeletevalue dontcreatekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\md-paste"; ValueType: none; Flags: uninsdeletekey dontcreatekey

[Run]
Filename: "{app}\md-paste.exe"; Description: "Start md-paste now"; Flags: postinstall nowait skipifsilent

[UninstallDelete]
; Preview window cache. Settings in %APPDATA%\md-paste are kept.
Type: filesandordirs; Name: "{localappdata}\md-paste"

[Code]
function IsFirstInstall: Boolean;
begin
  Result := not RegKeyExists(HKCU,
    'Software\Microsoft\Windows\CurrentVersion\Uninstall\md-paste_is1');
end;

{ Portable copies carry the version in their name. Only one md-paste can run at a
  time, so a running one would stop the installed app from starting. }
procedure StopPortable;
var
  Locator, Service, Found, Process: Variant;
  I: Integer;
begin
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Service := Locator.ConnectServer('.', 'root\CIMV2');
    Found := Service.ExecQuery(
      'SELECT * FROM Win32_Process WHERE Name LIKE ''md-paste-%portable%.exe''');
    for I := 0 to Found.Count - 1 do
    begin
      Process := Found.ItemIndex(I);
      Process.Terminate();
    end;
  except
    Log('Could not look for portable copies: ' + GetExceptionMessage);
  end;
end;

{ The tray app has no window to close, so stop it before replacing the file. }
procedure StopApp;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM md-paste.exe', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopPortable;
  StopApp;
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    StopApp;
end;
