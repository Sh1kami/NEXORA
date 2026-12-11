[Setup]
AppId=NEXORA.Desktop
AppName=NEXORA
AppVersion=0.1.0
DefaultDirName={localappdata}\Programs\NEXORA
DefaultGroupName=NEXORA
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Nexora-Setup
SetupIconFile=nexora.ico
VersionInfoVersion=0.1.0
VersionInfoCompany=NEXORA
VersionInfoDescription=NEXORA Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\dist\Nexora.exe"; DestDir: "{app}"; Flags: ignoreversion

[INI]
Filename: "{app}\nexora-installed"; Section: "NEXORA"; Key: "Installed"; String: "1"; Flags: uninsdeletesection

[UninstallDelete]
Type: files; Name: "{app}\nexora-installed"

[Icons]
Name: "{group}\NEXORA"; Filename: "{app}\Nexora.exe"
Name: "{autodesktop}\NEXORA"; Filename: "{app}\Nexora.exe"; Tasks: desktopicon
