; Xime Config Generator — Inno Setup 脚本（Windows 安装包）。
;
; CI：choco install innosetup 后 `iscc ximecgen.iss /DMyAppVersion=<ver>`；
; 本地同。无代码签名证书：SmartScreen 会提示「未知发布者」，属预期（见 docs/packaging.md）。
; 签名流程（有证书后）：[Files] 后接 signtool sign /fd sha256 /tr <timestamp url>，
; 未签名安装器本身也可选签。

#define MyApp "Xime Config Generator"
#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

[Setup]
AppId={{de0fe9fe-670e-441e-9686-656a80a377c7}
AppName={#MyApp}
AppVersion={#MyAppVersion}
AppPublisher=Xime Org
AppPublisherURL=https://github.com/ximeiorg/ximecgen
DefaultDirName={autopf}\{#MyApp}
DefaultGroupName={#MyApp}
DisableProgramGroupPage=yes
OutputDir=.
OutputBaseFilename=ximecgen-{#MyAppVersion}-setup
UninstallDisplayIcon={app}\ximecgen.ico
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\..\LICENSE

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\target\release\ximecgen-desktop.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\xcg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\fonts\*"; DestDir: "{app}\fonts"; Flags: ignoreversion
Source: "..\..\packaging\icons\ximecgen.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSES\*"; DestDir: "{app}\LICENSES"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyApp}"; Filename: "{app}\ximecgen-desktop.exe"; IconFilename: "{app}\ximecgen.ico"
Name: "{group}\xcg (CLI)"; Filename: "{app}\xcg.exe"; IconFilename: "{app}\ximecgen.ico"; Parameters: "--help"
Name: "{group}\{cm:UninstallProgram,{#MyApp}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyApp}"; Filename: "{app}\ximecgen-desktop.exe"; IconFilename: "{app}\ximecgen.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\ximecgen-desktop.exe"; Description: "{cm:LaunchProgram,{#MyApp}}"; Flags: nowait postinstall skipifsilent