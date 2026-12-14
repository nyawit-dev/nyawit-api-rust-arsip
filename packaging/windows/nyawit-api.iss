; Inno Setup script. Dipanggil CI dengan:
; ISCC.exe /DAppVersion=1.0.1 packaging\windows\nyawit-api.iss
#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif
#define AppName "Nyawit API"
#define AppPublisher "Nyawit Dev"

[Setup]
AppId={{8F3A2C41-6B7D-4E1A-9C52-1A2B3C4D5E6F}}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={autopf}\Nyawit API
DefaultGroupName=Nyawit API
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=nyawit-api-{#AppVersion}-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog

[Tasks]
Name: "desktopicon"; Description: "Buat ikon di Desktop"; GroupDescription: "Ikon tambahan:"; Flags: unchecked

[Files]
Source: "..\..\target\release\nyawit-api.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\nyawit-api-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Nyawit API"; Filename: "{app}\nyawit-api.exe"
Name: "{group}\Nyawit API CLI"; Filename: "{app}\nyawit-api-cli.exe"
Name: "{autodesktop}\Nyawit API"; Filename: "{app}\nyawit-api.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\nyawit-api.exe"; Description: "Jalankan Nyawit API"; Flags: nowait postinstall skipifsilent
