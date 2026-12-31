; ZynkN Windows Installer (Inno Setup 6)
; Compilar con: installer\build-release.ps1 (o ISCC.exe installer\zynkn.iss)

#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
#ifndef StageDir
  #define StageDir "..\dist\ZynkN-v0.2.0-win64"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{B7A4F2C8-4E19-4C5D-9A71-3F8E6D2C510A}
AppName=ZynkN
AppVersion={#AppVersion}
AppVerName=ZynkN {#AppVersion}
AppPublisher=ZynkN
AppPublisherURL=https://github.com/yeosinn/zynkn
AppSupportURL=https://github.com/yeosinn/zynkn/issues
AppUpdatesURL=https://github.com/yeosinn/zynkn/releases
DefaultDirName={localappdata}\Programs\ZynkN
DefaultGroupName=ZynkN
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=ZynkN-Setup-v{#AppVersion}-win64
SetupIconFile=..\crates\zynkn-ui\assets\zynkn.ico
UninstallDisplayIcon={app}\zynkn.exe
UninstallDisplayName=ZynkN Browser
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
DisableProgramGroupPage=yes
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\ZynkN"; Filename: "{app}\zynkn.exe"; IconFilename: "{app}\zynkn.ico"
Name: "{autodesktop}\ZynkN"; Filename: "{app}\zynkn.exe"; IconFilename: "{app}\zynkn.ico"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\zynkn.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\zynkn.exe"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\zynkn.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"
Root: HKA; Subkey: "Software\Classes\zynkn"; ValueType: string; ValueName: ""; ValueData: "URL:ZynkN Protocol"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\zynkn"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\zynkn\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\zynkn.exe,0"
Root: HKA; Subkey: "Software\Classes\zynkn\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\zynkn.exe"" ""%1"""

[Run]
Filename: "{app}\zynkn.exe"; Description: "Abrir ZynkN ahora"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\locales"

[Code]
function HasWebView2Runtime(): Boolean;
var
  Version: String;
begin
  Result :=
    (RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKCU, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0'));
end;

function InitializeSetup(): Boolean;
var
  ErrCode: Integer;
begin
  Result := True;
  if not HasWebView2Runtime() then
  begin
    if MsgBox(
      'ZynkN utiliza Microsoft Edge WebView2 Runtime para reproducir vídeo H.264, Twitch y contenido DRM.' + #13#10 + #13#10 +
      'No se ha detectado en este equipo. ¿Quieres abrir la página oficial de Microsoft para instalarlo ahora?',
      mbConfirmation,
      MB_YESNO
    ) = IDYES then
    begin
      ShellExec('open', 'https://go.microsoft.com/fwlink/p/?LinkId=2124703', '', '', SW_SHOWNORMAL, ewNoWait, ErrCode);
    end;
  end;
end;
