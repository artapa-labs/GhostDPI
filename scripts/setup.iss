; GhostDPI setup (Inno Setup 7). Installs the native v2.0.1 binaries into C:\Program Files\GhostDPI,
; cleans up any legacy v1.x PowerShell scripts while preserving state.json and site lists, adds
; Start Menu shortcuts (desktop on request) and an entry in Windows' installed apps, then opens
; GhostDPI.exe to guide first-time setup or silently restart an upgraded service.
; scripts\package.ps1 compiles it with /DAppVersion=x.y.z.
; Copyright (c) 2026 Artapa. MIT License (LICENSE).

#ifndef AppVersion
  #error AppVersion is not defined: build the setup with scripts\package.ps1
#endif

[Setup]
AppId={{F8C31947-8FF3-460F-83FA-78DD52ACD0E5}
AppName=GhostDPI
AppVersion={#AppVersion}
AppPublisher=Artapa
AppPublisherURL=https://github.com/artapa-labs/GhostDPI
AppSupportURL=https://github.com/artapa-labs/GhostDPI/issues
AppUpdatesURL=https://github.com/artapa-labs/GhostDPI/releases
AppCopyright=Copyright (c) 2026 Artapa
VersionInfoVersion={#AppVersion}
VersionInfoCompany=Artapa
VersionInfoDescription=GhostDPI setup
VersionInfoProductName=GhostDPI
SetupArchitecture=x64
MinVersion=10.0
PrivilegesRequired=admin
; GhostDPI expects C:\Program Files\GhostDPI, so the user cannot change it.
DefaultDirName={autopf}\GhostDPI
DisableDirPage=yes
DefaultGroupName=GhostDPI
DisableProgramGroupPage=yes
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage
WizardStyle=modern
; PrepareToInstall stops the engine and UI cleanly itself.
CloseApplications=no
UsedUserAreasWarning=no
SourceDir=..
OutputBaseFilename=GhostDPI-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
UninstallDisplayName=GhostDPI
ChangesAssociations=yes
SetupIconFile=app\ghostdpi.ico
UninstallDisplayIcon={app}\GhostDPI.exe
WizardImageFile=assets\setup-side-202.png,assets\setup-side-336.png,assets\setup-side-430.png,assets\setup-side-534.png
WizardSmallImageFile=assets\setup-small-58.png,assets\setup-small-77.png,assets\setup-small-97.png,assets\setup-small-116.png,assets\setup-small-159.png

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"

[Messages]
en.SetupAppTitle=Setup
en.SetupWindowTitle=%1 | Setup
en.UninstallAppTitle=Uninstall
en.UninstallAppFullTitle=%1 | Uninstall
en.WizardSelectTasks=Select additional tasks.
en.SelectTasksDesc=
en.SelectTasksLabel2=Select the additional tasks you want Setup to perform while installing [name], then click 'Next'.
en.WizardReady=Ready to install.
en.ReadyLabel1=
en.ReadyLabel2a=Click 'Install' to start the installation, or click 'Back' to review or change the settings.
en.ReadyLabel2b=Click 'Install' to start the installation.
en.WizardPreparing=Preparing to install...
en.PreparingDesc=
en.WizardInstalling=Installing...
en.InstallingLabel=
en.FinishedHeadingLabel=Completing the [name] setup...
en.ClickFinish=Click 'Finish' to exit Setup.
tr.SetupAppTitle=Kurulum
tr.SetupWindowTitle=%1 | Kurulum
tr.UninstallAppTitle=Kaldırma
tr.UninstallAppFullTitle=%1 | Kaldırma
tr.WizardSelectTasks=Ek işlemleri seçin.
tr.SelectTasksDesc=
tr.SelectTasksLabel2=[name] kurulumu sırasında yapılmasını istediğiniz ek işlemleri seçin ve 'Sonraki' butonuna tıklayın.
tr.WizardReady=Kurulmaya hazır.
tr.ReadyLabel1=
tr.ReadyLabel2a=Kuruluma başlamak için 'Kur' butonuna, ayarları gözden geçirip değiştirmek için 'Önceki' butonuna tıklayın.
tr.ReadyLabel2b=Kuruluma başlamak için 'Kur' butonuna tıklayın.
tr.WizardPreparing=Kuruluma hazırlanılıyor...
tr.PreparingDesc=
tr.WizardInstalling=Kuruluyor...
tr.InstallingLabel=
tr.FinishedHeadingLabel=[name] kurulumu tamamlanıyor...
tr.ClickFinish=Kurulum yardımcısından çıkmak için 'Bitti' butonuna tıklayın.

[CustomMessages]
en.ManualName=GhostDPI Manual
tr.ManualName=GhostDPI Manuel
en.TrayName=GhostDPI Tray
tr.TrayName=GhostDPI Tepsi
en.DesktopIcon=Create a desktop shortcut.
tr.DesktopIcon=Masaüstü simgesi oluşturulsun.
en.StartAfter=Open GhostDPI to measure and install the service.
tr.StartAfter=Ölçüm ve hizmet kurulumu için GhostDPI'ı aç.

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Flags: unchecked

[InstallDelete]
; Clean up all legacy v1.x PowerShell scripts and launchers on upgrade (state.json is preserved).
Type: files; Name: "{app}\goodbyedpi.exe"
Type: files; Name: "{app}\ghostdpi.log"
Type: files; Name: "{app}\GhostDPI.ps1"
Type: files; Name: "{app}\GhostDPI-Tray.ps1"
Type: files; Name: "{app}\lang.json"
Type: files; Name: "{app}\GhostDPI-Manuel.cmd"
Type: files; Name: "{app}\GhostDPI-Tepsi.cmd"
Type: files; Name: "{app}\GhostDPI-Tepsi.ps1"
Type: files; Name: "{app}\GhostDPI.cmd"
Type: files; Name: "{app}\GhostDPI-Manual.cmd"
Type: files; Name: "{app}\GhostDPI-Tray.cmd"
Type: files; Name: "{app}\app\panel.ps1"
Type: files; Name: "{app}\app\tray.ps1"
Type: files; Name: "{app}\app\lang.json"
Type: files; Name: "{userdesktop}\GhostDPI.lnk"; Tasks: desktopicon

[Files]
Source: "bin\GhostDPI.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "bin\ghostdpi-engine.exe"; DestDir: "{app}"; Flags: ignoreversion
; WinDivert keeps the version check so an unchanged driver is not replaced while loaded.
Source: "bin\WinDivert.dll"; DestDir: "{app}"
Source: "bin\WinDivert64.sys"; DestDir: "{app}"
Source: "app\ghostdpi.ico"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "licenses\LICENSE-windivert.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "licenses\LICENSE-onest.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "licenses\LICENSE-gpl-3.0.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{group}\GhostDPI"; Filename: "{app}\GhostDPI.exe"; WorkingDir: "{app}"
Name: "{group}\{cm:ManualName}"; Filename: "{app}\GhostDPI.exe"; Parameters: "--manual"; WorkingDir: "{app}"
Name: "{group}\{cm:TrayName}"; Filename: "{app}\GhostDPI.exe"; Parameters: "--tray"; WorkingDir: "{app}"
Name: "{autodesktop}\GhostDPI"; Filename: "{app}\GhostDPI.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
; Update over an installed service: restart it silently with saved settings preserved.
Filename: "{app}\GhostDPI.exe"; Parameters: "--apply-update"; Flags: runhidden waituntilterminated; Check: ServiceExisted
; First install: open GhostDPI directly on the guided setup wizard.
Filename: "{app}\GhostDPI.exe"; Parameters: "--install --lang {language}"; Description: "{cm:StartAfter}"; Flags: postinstall skipifsilent nowait; Check: not ServiceExisted

[UninstallRun]
; Stops and removes the GhostDPI service and WinDivert driver before files are deleted.
Filename: "{app}\GhostDPI.exe"; Parameters: "--uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "GhostDPICleanup"

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
var
  HadService: Boolean;

function ServiceExisted: Boolean;
begin
  Result := HadService;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  if CompareText(ExpandConstant('{app}'), ExpandConstant('{autopf}\GhostDPI')) <> 0 then
  begin
    Result := ExpandConstant('{autopf}\GhostDPI') + ' only.';
    Exit;
  end;
  HadService := RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\GhostDPI');
  Exec(ExpandConstant('{sys}\net.exe'), 'stop GhostDPI', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM ghostdpi-engine.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM GhostDPI.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Exec(ExpandConstant('{sys}\sc.exe'), 'stop WinDivert', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;
