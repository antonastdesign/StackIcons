; Скрипт установщика для Stack Icons (64-bit)

#define MyAppName "Stack Icons"
#define MyAppExeName "stack_icons.exe"
#define MyAppPublisher "Антон Астафуров & AI Assistant Google"
#define MyAppVersion GetStringFileInfo("target\release\" + MyAppExeName, "ProductVersion")


[Setup]
; Уникальный идентификатор приложения (не меняй в будущих версиях для корректного обновления поверх)
AppId={{8F4B2C1A-9E3D-4A7B-B6C5-1D2E3F4A5B6C}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
VersionInfoVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=installer_output
OutputBaseFilename=StackIcons_Setup_{#MyAppVersion}_x64
SetupIconFile=assets\app.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern dynamic
; Даём пользователю выбор режима установки (для себя или для всех)
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
UsedUserAreasWarning=no
CloseApplications=yes


[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Ярлык в меню «Пуск» для открытия менеджера стеков
Name: "{group}\{#MyAppName} — Настройки"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Удалить {#MyAppName}"; Filename: "{uninstallexe}"
; Опциональный ярлык настроек на рабочем столе
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
; Автоматически убираем запись автозагрузки Дока при удалении программы
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "StackIconsDock"; Flags: uninsdeletevalue

[UninstallDelete]
; Удаляем служебную папку Дока в AppData при деинсталляции
Type: filesandordirs; Name: "{userappdata}\Stack Icons\dock_storage"

[Run]
; Предложить запустить менеджер стеков сразу после завершения установки
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
