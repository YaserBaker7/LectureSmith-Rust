; Inno Setup Script for LectureSmith — Rust Edition
; Generates a modern Windows Setup Installer & Uninstaller

#define MyAppName "LectureSmith (Rust Edition)"
#define MyAppShortName "LectureSmith Rust"
#define MyAppVersion "5.0.0"
#define MyAppPublisher "YaserBaker7"
#define MyAppURL "https://github.com/YaserBaker7/LectureSmith-Rust"
#define MyAppExeName "LectureSmith.exe"

[Setup]
AppId={{9B4E2C6F-3A71-4D89-B2E5-7C1D8F4A6E20}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppShortName}
DisableProgramGroupPage=yes
OutputDir=Output
OutputBaseFilename=LectureSmith-Rust-Setup-v{#MyAppVersion}
SetupIconFile=src-tauri\icons\icon.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce

[Files]
; Build the app first with .\build.ps1 so release\ contains the latest binaries
Source: "release\LectureSmith.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "release\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "release\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppShortName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppShortName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\LectureSmithRust"
