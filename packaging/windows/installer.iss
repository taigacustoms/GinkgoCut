; Inno Setup 6 script of the GinkgoCut installer (after the installer of
; ShokujoDX).
;
; tools\package-windows.ps1 runs it:
;   ISCC /DVersion=0.2.0 /DSource=<folder> /DOutputDir=<dist> installer.iss
;
; It installs for the current user (no administrator rights), or for all
; users when the user selects it. It adds a Start menu entry, the .gcut file
; type and, as a choice, "Open with" for artwork and cut files.

#define AppName "GinkgoCut"
#define AppExe "GinkgoCut.exe"
#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Source
  #define Source "..\..\dist\stage"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif

[Setup]
; The AppId is the same for each version, so a new version updates the old one.
AppId={{E62C2C10-25B9-4355-8604-8711849E90C3}
AppName={#AppName}
AppVersion={#Version}
AppVerName={#AppName} {#Version}
AppPublisher=GinkgoCut
VersionInfoVersion={#Version}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile=..\..\LICENSE
SetupIconFile=..\..\data\icon\app.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
OutputDir={#OutputDir}
OutputBaseFilename={#AppName}-{#Version}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
CloseApplications=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
en.FileTypes=File types:
en.ArtworkFiles=Add {#AppName} to "Open with" for artwork and cut files (SVG, DXF, PLT, AI)
en.ProjectType=GinkgoCut design

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "artworkfiles"; Description: "{cm:ArtworkFiles}"; GroupDescription: "{cm:FileTypes}"

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; GinkgoCut designs open with the program.
Root: HKA; Subkey: "Software\Classes\.gcut"; ValueType: string; ValueName: ""; ValueData: "GinkgoCut.Design"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.gcut\OpenWithProgids"; ValueType: string; ValueName: "GinkgoCut.Design"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\GinkgoCut.Design"; ValueType: string; ValueName: ""; ValueData: "{cm:ProjectType}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\GinkgoCut.Design\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\Classes\GinkgoCut.Design\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""
; Artwork and cut files: only "Open with"; the program that opens them now stays.
Root: HKA; Subkey: "Software\Classes\.svg\OpenWithProgids"; ValueType: string; ValueName: "GinkgoCut.Design"; ValueData: ""; Flags: uninsdeletevalue; Tasks: artworkfiles
Root: HKA; Subkey: "Software\Classes\.dxf\OpenWithProgids"; ValueType: string; ValueName: "GinkgoCut.Design"; ValueData: ""; Flags: uninsdeletevalue; Tasks: artworkfiles
Root: HKA; Subkey: "Software\Classes\.plt\OpenWithProgids"; ValueType: string; ValueName: "GinkgoCut.Design"; ValueData: ""; Flags: uninsdeletevalue; Tasks: artworkfiles
Root: HKA; Subkey: "Software\Classes\.ai\OpenWithProgids"; ValueType: string; ValueName: "GinkgoCut.Design"; ValueData: ""; Flags: uninsdeletevalue; Tasks: artworkfiles
; The program in the "Open with" list of Windows.
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".gcut"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".svg"; ValueData: ""; Tasks: artworkfiles
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".dxf"; ValueData: ""; Tasks: artworkfiles
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".plt"; ValueData: ""; Tasks: artworkfiles
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".ai"; ValueData: ""; Tasks: artworkfiles

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
