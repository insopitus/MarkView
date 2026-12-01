#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef AppSource
  #define AppSource "..\..\target\dist"
#endif

[Setup]
AppId={{59DC98EE-A136-40C9-A7BD-EB0CC50E37C2}
AppName=MarkView
AppVersion={#AppVersion}
AppPublisher=MarkView
DefaultDirName={localappdata}\Programs\MarkView
DisableDirPage=no
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\..\dist\windows
OutputBaseFilename=mark-view-{#AppVersion}-windows-x64-setup
SetupIconFile=..\..\assets\app-icons\128x128@2x.ico
UninstallDisplayIcon={app}\mark-view.exe
WizardStyle=modern light
WizardSmallImageFile=wizard-logo.bmp
WizardSmallImageBackColor=$FFFFFF
WizardImageStretch=no
WizardSizePercent=105,105
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
ChangesAssociations=yes

SetupLogging=yes
#ifdef Signed
SignTool=markview
SignedUninstaller=yes
SignedUninstallerDir={#AppSource}
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
SelectDirLabel3=Choose an install folder.
SelectTasksLabel2=Make MarkView easier to reach.
FinishedLabel=MarkView is ready. Open a Markdown file to begin.

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#AppSource}\mark-view.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#AppSource}\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"
Source: "..\..\THIRD_PARTY.md"; DestDir: "{app}"

[Icons]
Name: "{userprograms}\MarkView"; Filename: "{app}\mark-view.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\MarkView"; Filename: "{app}\mark-view.exe"; WorkingDir: "{app}"; Tasks: desktopicon

; "Open with" for Markdown files (not the default app): they are edited in place.
[Registry]
Root: HKA; Subkey: "Software\Classes\MarkView.Markdown"; ValueType: string; ValueName: ""; ValueData: "Markdown"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\MarkView.Markdown\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\mark-view.exe,0"
Root: HKA; Subkey: "Software\Classes\MarkView.Markdown\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\mark-view.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "MarkView.Markdown"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.markdown\OpenWithProgids"; ValueType: string; ValueName: "MarkView.Markdown"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Applications\mark-view.exe\SupportedTypes"; ValueType: string; ValueName: ".md"; ValueData: ""; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\mark-view.exe\SupportedTypes"; ValueType: string; ValueName: ".markdown"; ValueData: ""

[Run]
Filename: "{app}\mark-view.exe"; Description: "Launch MarkView"; Flags: nowait postinstall skipifsilent
