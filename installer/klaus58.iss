; Inno-Setup-Skript für K.L.A.U.S. Sequencer 58.
;
; Installiert pro Benutzer ohne Adminrechte nach %LOCALAPPDATA%\Programs,
; legt Startmenü-Eintrag, optional eine Desktop-Verknüpfung und die
; Dateizuordnung für .klaus58 an und kopiert Beispielprojekte nach
; Dokumente\KLAUS Sequencer 58\Beispiele.
;
; Bauen (aus dem Repository-Wurzelordner, nach cargo build --release):
;   iscc /DAppVersion=0.13.0 installer\klaus58.iss

#ifndef AppVersion
  #error AppVersion fehlt: iscc /DAppVersion=x.y.z installer\klaus58.iss
#endif

#define AppName "K.L.A.U.S. Sequencer 58"
#define AppExe "klaus-sequencer-58.exe"
#define ProgId "KLAUS58.Project"

[Setup]
; Die AppId nie ändern: Sie verbindet Updates und Deinstallation.
AppId={{B9662201-30CB-428A-AEFB-6DF6E0464CCB}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=kolkrabeofdoom
AppPublisherURL=https://github.com/kolkrabeofdoom/klaus-sequencer-58
AppSupportURL=https://github.com/kolkrabeofdoom/klaus-sequencer-58/issues
AppUpdatesURL=https://github.com/kolkrabeofdoom/klaus-sequencer-58/releases
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\KLAUS Sequencer 58
DisableProgramGroupPage=yes
DefaultGroupName={#AppName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\LICENSE
SetupIconFile=..\assets\klaus58-icon.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
ChangesAssociations=yes
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\target\installer
OutputBaseFilename=KLAUS-Sequencer-58-Setup

[Languages]
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
de.AssocTask=Projektdateien (.klaus58) mit K.L.A.U.S. öffnen
en.AssocTask=Open project files (.klaus58) with K.L.A.U.S.
de.AssocGroup=Dateizuordnung:
en.AssocGroup=File association:
de.ExamplesTask=Beispielprojekte nach Dokumente\KLAUS Sequencer 58\Beispiele kopieren
en.ExamplesTask=Copy example projects to Documents\KLAUS Sequencer 58\Beispiele
de.ProjectFile=K.L.A.U.S.-Projekt
en.ProjectFile=K.L.A.U.S. project

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "fileassoc"; Description: "{cm:AssocTask}"; GroupDescription: "{cm:AssocGroup}"
Name: "examples"; Description: "{cm:ExamplesTask}"

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
; Beispiele gehören danach der Person: nie überschreiben, nie mitdeinstallieren.
Source: "beispiele\*.klaus58"; DestDir: "{userdocs}\KLAUS Sequencer 58\Beispiele"; Tasks: examples; Flags: onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; Zuordnung nur für den angemeldeten Benutzer (HKA = HKCU bei Installation ohne Adminrechte).
Root: HKA; Subkey: "Software\Classes\.klaus58"; ValueType: string; ValueName: ""; ValueData: "{#ProgId}"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\.klaus58\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\{#ProgId}"; ValueType: string; ValueName: ""; ValueData: "{cm:ProjectFile}"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\{#ProgId}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe},0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\{#ProgId}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".klaus58"; ValueData: ""; Flags: uninsdeletekey

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
