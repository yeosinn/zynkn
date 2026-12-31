; ZynkN Custom Dark Windows Installer (Inno Setup 6.7+)
; Compilar con: installer\build-release.ps1 (o ISCC.exe installer\zynkn.iss)

#ifndef AppVersion
  #define AppVersion "0.6.0"
#endif
#ifndef StageDir
  #define StageDir "..\dist\ZynkN-v0.6.0-win64"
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
AppPublisherURL=https://n.zynkapp.es/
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
WizardStyle=modern dark hidebevels
WizardImageFile=assets\wizard-banner.bmp
WizardSmallImageFile=assets\wizard-small.bmp
WizardImageStretch=yes
WizardSizePercent=110,110
DisableProgramGroupPage=yes
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
spanish.WelcomeLabel1=Bienvenido a ZynkN
spanish.WelcomeLabel2=Vas a instalar ZynkN {#AppVersion}, un navegador nativo en Rust + GPUI (120 FPS) con ~18 MB de UI, motor WebView2 (Twitch y Netflix DRM), 20 extensiones, Ctrl+K, Incógnito InPrivate, RAM Budget y cero telemetría.%n%nPulsa «Siguiente» para continuar.
spanish.FinishedHeadingLabel=ZynkN está listo
spanish.FinishedLabelNoIcons=ZynkN se ha instalado correctamente en tu equipo.
spanish.FinishedLabel=ZynkN se ha instalado correctamente en tu equipo. Puedes abrirlo desde el menú Inicio o el icono creado.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "Opciones de acceso:"
Name: "autostart"; Description: "Iniciar ZynkN al encender Windows"; GroupDescription: "Opciones de acceso:"; Flags: unchecked
Name: "registerbrowser"; Description: "Registrar ZynkN para enlaces web (.html, .htm, .pdf y Aplicaciones predeterminadas)"; GroupDescription: "Integración con Windows:"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\ZynkN"; Filename: "{app}\zynkn.exe"; IconFilename: "{app}\zynkn.ico"
Name: "{autodesktop}\ZynkN"; Filename: "{app}\zynkn.exe"; IconFilename: "{app}\zynkn.ico"; Tasks: desktopicon

[Registry]
; App Paths + custom zynkn:// protocol
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\zynkn.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\zynkn.exe"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\zynkn.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"
Root: HKA; Subkey: "Software\Classes\zynkn"; ValueType: string; ValueName: ""; ValueData: "URL:ZynkN Protocol"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\zynkn"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\zynkn\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\zynkn.ico,0"
Root: HKA; Subkey: "Software\Classes\zynkn\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\zynkn.exe"" ""%1"""

; Optional autostart on Windows sign-in
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ZynkN"; ValueData: """{app}\zynkn.exe"""; Flags: uninsdeletevalue; Tasks: autostart

; Optional default-browser registration (HKCU, zero admin required)
Root: HKCU; Subkey: "Software\Classes\ZynkNHTML"; ValueType: string; ValueName: ""; ValueData: "ZynkN Web Document"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\ZynkNHTML\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\zynkn.ico,0"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\ZynkNHTML\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\zynkn.exe"" ""%1"""; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\ZynkNPDF"; ValueType: string; ValueName: ""; ValueData: "ZynkN PDF Document"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\ZynkNPDF\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\zynkn.ico,0"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Classes\ZynkNPDF\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\zynkn.exe"" ""%1"""; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\ZynkN"; ValueType: string; ValueName: ""; ValueData: "ZynkN"; Flags: uninsdeletekey; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\ZynkN\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "ZynkN Browser"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\ZynkN\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Navegador nativo en Rust + GPUI ligero en RAM"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\ZynkN\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "ZynkNHTML"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\ZynkN\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "ZynkNHTML"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\ZynkN\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pdf"; ValueData: "ZynkNPDF"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\ZynkN\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "ZynkNHTML"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\ZynkN\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "ZynkNHTML"; Tasks: registerbrowser
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "ZynkN"; ValueData: "Software\Clients\StartMenuInternet\ZynkN\Capabilities"; Flags: uninsdeletevalue; Tasks: registerbrowser

[Run]
Filename: "{app}\zynkn.exe"; Description: "Abrir ZynkN ahora"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\locales"

[Code]
var
  WebView2Page: TOutputProgressWizardPage;

function HasWebView2Runtime(): Boolean;
var
  Version: String;
begin
  Result :=
    (RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKCU, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0'));
end;

procedure InitializeWizard();
begin
  WebView2Page := CreateOutputProgressPage(
    'Preparando motor web',
    'Instalando Microsoft Edge WebView2 Runtime si es necesario…'
  );
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
  BootstrapperPath: String;
begin
  Result := '';
  if not HasWebView2Runtime() then
  begin
    BootstrapperPath := ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe');
    WebView2Page.Show;
    try
      WebView2Page.SetText('Descargando WebView2 Evergreen oficial de Microsoft…', 'Solo ocurre una vez si falta en el sistema.');
      try
        DownloadTemporaryFile('https://go.microsoft.com/fwlink/p/?LinkId=2124703', 'MicrosoftEdgeWebview2Setup.exe', '', nil);
        if FileExists(BootstrapperPath) then
        begin
          WebView2Page.SetText('Instalando WebView2 Runtime en segundo plano…', 'Espera unos segundos.');
          Exec(BootstrapperPath, '/silent /install', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
        end;
      except
        // Fallback non-blocking: user can still finish installing ZynkN and install WebView2 manually.
      end;
    finally
      WebView2Page.Hide;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usUninstall) and (not UninstallSilent) then
  begin
    if DirExists(ExpandConstant('{app}\.zynkn-profile')) then
    begin
      if MsgBox(
        '¿Quieres borrar también tu perfil local (marcadores, historial, extensiones y bóveda de contraseñas)?' + #13#10 +
        'Pulsa «No» si vas a reinstalar o actualizar más adelante.',
        mbConfirmation,
        MB_YESNO or MB_DEFBUTTON2
      ) = IDYES then
      begin
        DelTree(ExpandConstant('{app}\.zynkn-profile'), True, True, True);
      end;
    end;
  end;
end;
