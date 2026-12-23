; Inno Setup script for PDF2MD.
;
; Build it with scripts\package.ps1, which stages the files in dist\PDF2MD-<version>-win-x64
; and calls the compiler as:
;   ISCC.exe /DAppVersion=<version> /DSourceDir=<staging folder> /DOutputDir=<dist> installer\pdf2md.iss

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #error SourceDir must point at the staged release files (see scripts\package.ps1).
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

#define AppName "PDF2MD"
#define AppExe "PDF2MD.exe"
#define AppPublisher "The PDF2MD contributors"
#define AppUrl "https://github.com/deba33/pdftomd"

[Setup]
; Keep AppId unchanged across releases so upgrades replace the old version.
AppId={{8D1C21B7-9C20-4188-B3F5-4A5EF57C5739}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}/issues
AppUpdatesURL={#AppUrl}/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; Installs for the current user without administrator rights; users can
; choose "Install for all users" in the dialog, which asks for elevation.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
LicenseFile=..\LICENSE
SetupIconFile=..\assets\icons\icon.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
OutputDir={#OutputDir}
OutputBaseFilename={#AppName}-{#AppVersion}-setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} installer

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "pdfcontextmenu"; Description: "Add ""Convert with PDF2MD"" to the right-click menu of PDF files"; GroupDescription: "Integration:"

[Files]
Source: "{#SourceDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\DirectML.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#SourceDir}\README.txt"; DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "{#SourceDir}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion recursesubdirs
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; Right-click menu entry for .pdf files ("HKA" is the current user, or the
; machine when installed for all users). Removed again on uninstall.
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.pdf\shell\PDF2MD"; ValueType: string; ValueName: ""; ValueData: "Convert with PDF2MD"; Flags: uninsdeletekey; Tasks: pdfcontextmenu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.pdf\shell\PDF2MD"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExe}"",0"; Tasks: pdfcontextmenu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.pdf\shell\PDF2MD\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: pdfcontextmenu
; Lets "Open with" list PDF2MD for PDFs.
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".pdf"; ValueData: ""; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[Code]
// On uninstall, offer to remove the downloaded OCR models and settings in
// %LOCALAPPDATA%\PDF2MD and %APPDATA%\PDF2MD (kept by default, since the
// models are large and a reinstall can reuse them).
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ModelsDir, SettingsDir: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    ModelsDir := ExpandConstant('{localappdata}\PDF2MD');
    SettingsDir := ExpandConstant('{userappdata}\PDF2MD');
    if (DirExists(ModelsDir) or DirExists(SettingsDir)) and not UninstallSilent then
    begin
      if MsgBox('Also remove the downloaded OCR models and PDF2MD settings?' + #13#10 + #13#10 +
                ModelsDir + #13#10 + SettingsDir,
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      begin
        DelTree(ModelsDir, True, True, True);
        DelTree(SettingsDir, True, True, True);
      end;
    end;
  end;
end;
