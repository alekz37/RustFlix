; RustFlix Windows Installer (Inno Setup 6+)
; Build via: scripts\build_installer.ps1 (or: ISCC.exe /DAppVersion=0.1.0 installer\RustFlix.iss)

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

#define AppName "RustFlix"
#define AppPublisher "RustFlix"
#define AppExeName "RustFlix.exe"
#define SourceExe "..\target\release\RustFlix.exe"
#define SourceLicense "..\LICENSE"
#define SourceReadme "..\README.md"
#define AppIcon "..\crates\rustflix-gui\assets\rustflix_icon.ico"

[Setup]
AppId={{8D6E4A2C-3B7F-4D19-9A5E-6C1F2B8E4010}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
LicenseFile={#SourceLicense}
OutputDir=..\target\dist
OutputBaseFilename=RustFlix-Installer-{#AppVersion}-x64
SetupIconFile={#AppIcon}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequiredOverridesAllowed=dialog
UninstallDisplayIcon={app}\{#AppExeName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceLicense}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceReadme}"; DestDir: "{app}"; Flags: ignoreversion isreadme

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
