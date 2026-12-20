[Setup]
AppId=NEXORA.Desktop
AppName=NEXORA
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\NEXORA
DefaultGroupName=NEXORA
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#BuildDir}
OutputBaseFilename=Nexora-Setup
SetupIconFile=nexora.ico
VersionInfoVersion={#NumericVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoCompany=NEXORA
VersionInfoDescription=NEXORA Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern dark polar includetitlebar
DisableWelcomePage=no
WizardImageFile=wizard-brand.png
WizardSmallImageFile=wizard-mark.png

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#BuildDir}\Nexora.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\update.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\update-recovery.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#VoiceBundleDir}\model.bin"; DestDir: "{app}\voice\b5907"; Flags: ignoreversion
Source: "{#VoiceBundleDir}\Release\whisper-cli.exe"; DestDir: "{app}\voice\b5907\Release"; Flags: ignoreversion
Source: "{#VoiceBundleDir}\Release\*.dll"; DestDir: "{app}\voice\b5907\Release"; Flags: ignoreversion
Source: "third-party\whisper-cpp-LICENSE.txt"; DestDir: "{app}\voice\b5907"; Flags: ignoreversion
Source: "third-party\whisper-model-LICENSE.txt"; DestDir: "{app}\voice\b5907"; Flags: ignoreversion
Source: "{#WebViewBootstrap}"; Flags: dontcopy

[INI]
Filename: "{app}\nexora-installed"; Section: "NEXORA"; Key: "Installed"; String: "1"; Flags: uninsdeletesection

[UninstallDelete]
Type: files; Name: "{app}\nexora-installed"

[Icons]
Name: "{autodesktop}\NEXORA"; Filename: "{app}\Nexora.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Nexora.exe"; Description: "Запустить NEXORA"; Flags: nowait postinstall skipifsilent

[Code]
const
  WebViewKey = 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

procedure InitializeWizard;
begin
  WizardForm.WelcomeLabel1.Caption := 'NEXORA · Windows x64';
  WizardForm.WelcomeLabel2.Caption := 'Every step counts.' + #13#10#13#10 +
    'Твой персональный финансовый помощник для Majestic RP.' + #13#10#13#10 +
    'Установщик добавит приложение и независимый обновлятор.';
end;

function HasWebView2: Boolean;
var
  Version: String;
begin
  Result := (RegQueryStringValue(HKLM32, WebViewKey, 'pv', Version) and
    (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKCU, WebViewKey, 'pv', Version) and
    (Version <> '') and (Version <> '0.0.0.0'));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ExitCode: Integer;
begin
  Result := '';
  if HasWebView2 then
    Exit;
  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if (not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install',
    '', SW_HIDE, ewWaitUntilTerminated, ExitCode)) or (ExitCode <> 0) or (not HasWebView2) then
    Result := 'Для работы NEXORA требуется Microsoft Edge WebView2 Runtime. Установите WebView2 и повторите запуск установщика.';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Value: String;
begin
  if Step <> usUninstall then
    Exit;
  if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'NEXORA.Desktop', Value) and
     ((CompareText(Value, '"' + ExpandConstant('{app}\Nexora.exe') + '"') = 0) or
      (CompareText(Value, '"' + ExpandConstant('{app}\Nexora.exe') + '" --tray') = 0)) then
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'NEXORA.Desktop');
end;
