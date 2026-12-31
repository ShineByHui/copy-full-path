# CopyFullPath

<img src="assets/icon.png" width="96" align="right" alt="CopyFullPath 图标">

一个 Windows 右键菜单小工具：在文件、文件夹或磁盘上右键即可复制其绝对路径，并附带一个基于 [CPUI](https://cpui.io) 的轻量管理面板。

## 功能

- 右键菜单「复制绝对路径」，覆盖文件、文件夹和磁盘
- 路径分隔符可选 Windows 反斜杠或正斜杠，可选在路径前后加双引号
- 菜单项显示应用自身图标
- 管理面板：安装/卸载右键菜单、格式设置与实时预览、「设置 / 关于」标签页
- 全部写入 `HKCU`，安装、卸载都不需要管理员权限
- 支持绿色单文件 exe，也支持 Inno Setup 安装包

## 安装使用

### 方式一：安装包（推荐）

1. 运行 `scripts/installer-windows.ps1`，生成 `dist\CopyFullPath-Setup-<版本>.exe`
2. 双击安装包，按中文向导安装（默认目录 `D:\CopyFullPath`，默认勾选添加右键菜单）
3. 卸载可通过「设置 → 应用」或开始菜单中的卸载快捷方式，会一并清理右键菜单注册表项

### 方式二：便携版

1. 运行 `scripts/package-windows.ps1`，生成 `dist\CopyFullPath.exe` 和 `dist\CopyFullPath-<版本>-win64.zip`
2. 双击 `CopyFullPath.exe`，点击「安装到右键菜单」

安装后在文件、文件夹或磁盘上右键，选择「复制绝对路径」即可；Windows 11 中该项位于「显示更多选项」二级菜单内。

## 开发

环境要求：Windows 10/11，Rust 1.89+（edition 2024）。

```powershell
cargo run    # 启动管理面板
cargo test   # 无头运行全部测试（含 cpui-test 界面测试，不弹窗）
```

命令行模式（右键菜单实际调用方式）：

```powershell
CopyFullPath.exe --copy "C:\path\to\file.txt"
```

## 打包

便携版只需 Rust；安装包还需要 Inno Setup 6（`winget install --id JRSoftware.InnoSetup -e --scope user`）。

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\package-windows.ps1     # 便携版 exe + zip
powershell -ExecutionPolicy Bypass -File .\scripts\installer-windows.ps1   # 安装包（含便携版 exe）
```

产物统一输出到 `dist/`（已在 `.gitignore` 中忽略）。

## 注册表位置

| 用途 | 位置 |
| --- | --- |
| 右键菜单（三个 scope） | `HKCU\Software\Classes\{*、Directory、Drive}\shell\CopyFullPath` |
| 复制格式配置 | `HKCU\Software\CopyFullPath`（`Format` / `Quote` 两个值） |

## 目录结构

```
src/main.rs        应用入口、注册表逻辑、管理面板（设置 / 关于）
src/tests.rs       无头测试（格式、注册表生命周期、cpui-test 界面测试）
assets/            SVG 图标源文件与生成的 ico / png
scripts/           Windows 便携版 / 安装包脚本、Inno Setup 脚本、简体中文语言包
build.rs           将 ico 嵌入 exe、写入版本资源
.github/workflows  GitHub Actions：测试、打包、按 tag 发布 Release
```

## 已知限制

- 多选时只复制第一个选中的路径（右键菜单静态动词的 `%1` 限制）
- Windows 11 一级右键菜单需要 COM Shell Extension + MSIX 打包，本项目不做，因此显示在「显示更多选项」中

## CI/CD

[.github/workflows/windows.yml](.github/workflows/windows.yml)：

- push / PR：在 `windows-latest` 上运行 `cargo test`，并打包便携版与安装包上传为构建产物
- 推送 `v*` 标签：自动创建 GitHub Release，附带 `CopyFullPath-Setup-<版本>.exe` 与 `CopyFullPath-<版本>-win64.zip`
