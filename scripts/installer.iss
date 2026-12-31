; Inno Setup 安装包脚本：由 installer-windows.ps1 调用，一般不需要手动运行
; AppVersion / AppExe / OutputDir 由打包脚本通过 /D 传入，避免版本号和路径在两处维护
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef AppExe
  #define AppExe "..\dist\CopyFullPath.exe"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif
; 图标按内容哈希命名，Icon 注册表指向它；图标更新后路径变化，避免 Explorer 缓存旧图标
#ifndef IconName
  #define IconName "CopyFullPath.ico"
#endif

#define AppName "CopyFullPath"
#define MenuLabel "复制绝对路径"

[Setup]
; 固定 GUID 标识同一应用，升级安装靠它识别，不要改动
AppId={{6F0C2A1B-8D4E-4A7C-9B3F-2E5D1C8A7B6E}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppName}
DefaultDirName={code:GetDefaultDir}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; 只装当前用户，不弹 UAC；与 HKCU 下的右键菜单保持一致
PrivilegesRequired=lowest
OutputDir={#OutputDir}
OutputBaseFilename=CopyFullPath-Setup-{#AppVersion}
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\CopyFullPath.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "chinesesimplified"; MessagesFile: "languages\ChineseSimplified.isl"

[Tasks]
; checkedonce：默认勾选，用户取消后重装时记住选择
Name: "contextmenu"; Description: "添加到右键菜单（复制绝对路径）"; GroupDescription: "附加任务："; Flags: checkedonce
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务："; Flags: unchecked

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "CopyFullPath.exe"; Flags: ignoreversion
Source: "..\assets\icon.ico"; DestDir: "{app}"; DestName: "{#IconName}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\CopyFullPath.exe"
Name: "{group}\卸载 {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\CopyFullPath.exe"; Tasks: desktopicon

[Registry]
; 与程序面板「安装到右键菜单」写入相同结构和值；uninsdeletekey 保证卸载时连带 command 子键一起清掉
Root: HKCU; Subkey: "Software\Classes\*\shell\CopyFullPath"; ValueType: string; ValueName: ""; ValueData: "{#MenuLabel}"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\*\shell\CopyFullPath"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#IconName}"""; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\*\shell\CopyFullPath\command"; ValueType: string; ValueName: ""; ValueData: """{app}\CopyFullPath.exe"" --copy ""%1"""; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\CopyFullPath"; ValueType: string; ValueName: ""; ValueData: "{#MenuLabel}"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\CopyFullPath"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#IconName}"""; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\CopyFullPath\command"; ValueType: string; ValueName: ""; ValueData: """{app}\CopyFullPath.exe"" --copy ""%1"""; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Drive\shell\CopyFullPath"; ValueType: string; ValueName: ""; ValueData: "{#MenuLabel}"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Drive\shell\CopyFullPath"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#IconName}"""; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Drive\shell\CopyFullPath\command"; ValueType: string; ValueName: ""; ValueData: """{app}\CopyFullPath.exe"" --copy ""%1"""; Tasks: contextmenu

[Run]
Filename: "{app}\CopyFullPath.exe"; Description: "运行 {#AppName}"; Flags: nowait postinstall skipifsilent

[Code]
// 默认装到 D 盘；机器没有 D 盘时退回当前用户的 Programs 目录，避免安装向导报路径无效
function GetDefaultDir(Param: String): String;
begin
  if DirExists('D:\') then
    Result := 'D:\CopyFullPath'
  else
    Result := ExpandConstant('{autopf}\CopyFullPath');
end;
