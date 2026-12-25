; Glasspaper Native per-user installer (Inno Setup 6.x)
#ifndef AppVersion
  #define AppVersion "0.4.0"
#endif

[Setup]
AppId={{8C5E4F2A-6B7D-4E1A-9C3D-2F5A7B9D1E40}
AppName=Glasspaper Native
AppVersion={#AppVersion}
AppVerName=Glasspaper Native {#AppVersion}
AppPublisher=Glasspaper contributors
AppPublisherURL=https://github.com/galaxiaX/glasspaper-native
AppSupportURL=https://github.com/galaxiaX/glasspaper-native/issues
AppUpdatesURL=https://github.com/galaxiaX/glasspaper-native/releases
AppCopyright=MIT License
VersionInfoVersion={#AppVersion}.0
VersionInfoProductVersion={#AppVersion}
VersionInfoDescription=Glasspaper Native setup
DefaultDirName={localappdata}\Programs\GlasspaperNative
DefaultGroupName=Glasspaper Native
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=GlasspaperNative-Setup-{#AppVersion}
SetupIconFile=..\icons\icon.ico
UninstallDisplayIcon={app}\glasspaper-native.exe
UninstallDisplayName=Glasspaper Native
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
MinVersion=10.0
CloseApplications=no
RestartApplications=no
LicenseFile=..\LICENSE
InfoBeforeFile=..\README.md
DisableWelcomePage=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "autostart"; Description: "Start Glasspaper Native quietly when I sign in to Windows"; GroupDescription: "Startup:"; Flags: unchecked
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked

[Files]
Source: "..\target\release\glasspaper-native.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.th.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\Inter-LICENSE.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\docs\glasspaper-th.png"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\docs\glasspaper-en.png"; DestDir: "{app}\docs"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Glasspaper Native.lnk"; Filename: "{app}\glasspaper-native.exe"; WorkingDir: "{app}"; Comment: "Glasspaper Native settings and desktop clock"
Name: "{userdesktop}\Glasspaper Native.lnk"; Filename: "{app}\glasspaper-native.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Glasspaper Native"; ValueData: """{app}\glasspaper-native.exe"" --autostart"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\glasspaper-native.exe"; Description: "Launch Glasspaper Native"; Flags: nowait postinstall skipifsilent

[Code]
procedure StopGlasspaper;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM glasspaper-native.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(250);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopGlasspaper;
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  StopGlasspaper;
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    // Silent/unattended uninstall keeps data by default; the interactive uninstaller asks.
    if UninstallSilent then Exit;
    if MsgBox('Also delete your Glasspaper Native settings, saved profiles and generated wallpapers?' + #13#10 +
              'Choose No to keep them for a future install.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(ExpandConstant('{userappdata}\GlasspaperNative'), True, True, True);
  end;
end;
