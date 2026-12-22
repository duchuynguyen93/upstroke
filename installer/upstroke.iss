#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

; Adapted from duchuynguyen93/assay installer/assay.iss (MIT).
; Vietnamese.isl is unofficial: not bundled with Inno Setup. Use it only if it is installed.
#define HaveVietnamese FileExists(CompilerPath + "Languages\Vietnamese.isl")

[Setup]
; Fixed AppId: a later install overwrites the earlier one. Never change this GUID.
AppId={{CAE41325-A7BE-45BF-A567-6C8CFAA4B609}
AppName=Upstroke
AppVersion={#AppVersion}
DefaultDirName={autopf}\Upstroke
DefaultGroupName=Upstroke
PrivilegesRequired=lowest
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\upstroke.exe
SetupIconFile=..\crates\app\assets\icon\upstroke.ico
OutputDir=..\dist
OutputBaseFilename=Upstroke-{#AppVersion}-windows-setup
LicenseFile=..\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Setup first waits for the "running" mutex (see [Code]); Restart Manager deals with what is left.
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
#if HaveVietnamese
Name: "vietnamese"; MessagesFile: "compiler:Languages\Vietnamese.isl"
#endif

[CustomMessages]
english.StillRunning=Upstroke is still running. Right-click its icon in the notification area, choose Quit, then click Retry.
#if HaveVietnamese
vietnamese.StillRunning=Upstroke vẫn đang chạy. Bấm chuột phải vào biểu tượng ở khay hệ thống, chọn Thoát, rồi bấm Thử lại.
#endif

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\upstroke.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Upstroke"; Filename: "{app}\upstroke.exe"
Name: "{autodesktop}\Upstroke"; Filename: "{app}\upstroke.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\upstroke.exe"; Description: "{cm:LaunchProgram,Upstroke}"; Flags: nowait postinstall skipifsilent

[Code]
const
  { Must equal MUTEX_NAME in crates/platform/src/windows.rs. }
  MutexName = 'UpstrokeRunning';
  WaitMs = 20000;

function AppRunning(): Boolean;
begin
  Result := CheckForMutexes(MutexName);
end;

{ Silent: wait up to 20 s for the app to quit. Interactive: ask the user to quit it, or cancel. }
function WaitForApp(Silent: Boolean): Boolean;
var
  Waited: Integer;
begin
  Result := True;
  if Silent then
  begin
    Waited := 0;
    while AppRunning() and (Waited < WaitMs) do
    begin
      Sleep(200);
      Waited := Waited + 200;
    end;
  end
  else
  begin
    while AppRunning() do
    begin
      if MsgBox(CustomMessage('StillRunning'), mbInformation, MB_RETRYCANCEL) = IDCANCEL then
      begin
        Result := False;
        Exit;
      end;
    end;
  end;
end;

function InitializeSetup(): Boolean;
begin
  Result := WaitForApp(WizardSilent);
end;

{ WizardSilent is not available in the uninstaller; it has its own flag. }
function InitializeUninstall(): Boolean;
begin
  Result := WaitForApp(UninstallSilent);
end;

{ The app writes the "start at login" value itself. Settings in %APPDATA%\Upstroke are kept. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Upstroke');
end;
