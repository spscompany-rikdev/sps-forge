; SPS Forge Windows Installer Script (Inno Setup 6)
; Builds a proper installer with Desktop Shortcut, Start Menu entry, and uninstaller.

#define MyAppName "SPS Forge"
#define MyAppVersion "2.6.0"
#define MyAppPublisher "SPS Company"
#define MyAppURL "https://github.com/spscompany-rikdev/sps-forge"
#define MyAppExeName "sps_forge_native.exe"

[Setup]
AppId={{8D6E7F2A-41C3-4F29-9D81-7F12E9C04A25}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\out
OutputBaseFilename=SPS_Forge_Setup_windows-x64
SetupIconFile=..\assets\sps_forge.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequiredOverridesAllowed=dialog

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\native-gui\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\sps_forge.ico"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "..\assets\sps_forge.png"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "..\tools\setup_linux_sandbox.py"; DestDir: "{app}\tools"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\sps_forge.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\sps_forge.ico"; Tasks: desktopicon
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
