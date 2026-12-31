# 安装包打包脚本：先复用 package-windows.ps1 生成 release exe，再用 Inno Setup 编译 Setup 安装程序
# 用法：powershell -ExecutionPolicy Bypass -File .\scripts\installer-windows.ps1
$ErrorActionPreference = 'Stop'
# 脚本在 scripts 子目录，切到仓库根目录，保证 Cargo.toml 和 dist 路径不变
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# 版本号从 Cargo.toml 读取，避免脚本里手写版本号与包版本漂移
$versionLine = Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionLine) { throw '无法从 Cargo.toml 读取 version' }
$version = $versionLine.Matches[0].Groups[1].Value

# 复用便携版打包，保证安装包内的 exe 与 dist 下一致
& (Join-Path $PSScriptRoot 'package-windows.ps1') -NoZip
if ($LASTEXITCODE -ne 0) { throw 'package-windows.ps1 执行失败' }

# 先找 PATH 里的 ISCC，再找默认安装目录；用户级安装默认落在 %LOCALAPPDATA%\Programs
$iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue | Select-Object -First 1).Source
if (-not $iscc) {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    $iscc = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}
if (-not $iscc) {
    throw '未找到 Inno Setup 的 ISCC.exe，请先安装：winget install --id JRSoftware.InnoSetup -e --scope user'
}

$exe = Join-Path $root 'dist\CopyFullPath.exe'
$dist = Join-Path $root 'dist'
$iss = Join-Path $PSScriptRoot 'installer.iss'

# 与 build.rs 相同的 FNV-1a 哈希：生成随图标内容变化的 ico 文件名，避免 Explorer 缓存旧菜单图标
Add-Type -TypeDefinition @"
public static class CopyFullPathIcon {
    public static string FileName(byte[] data) {
        unchecked {
            ulong hash = 14695981039346656037UL;
            foreach (byte b in data) {
                hash ^= b;
                hash *= 1099511628211UL;
            }
            return "CopyFullPath-" + hash.ToString("x16") + ".ico";
        }
    }
}
"@
$iconName = [CopyFullPathIcon]::FileName([System.IO.File]::ReadAllBytes((Join-Path $root 'assets\icon.ico')))

Write-Host '正在编译安装包...'
& $iscc "/DAppVersion=$version" "/DAppExe=$exe" "/DOutputDir=$dist" "/DIconName=$iconName" $iss
if ($LASTEXITCODE -ne 0) { throw 'ISCC 编译安装包失败' }

$setup = Join-Path $dist "CopyFullPath-Setup-$version.exe"
$size = [math]::Round((Get-Item -LiteralPath $setup).Length / 1MB, 2)
Write-Host ''
Write-Host '安装包已生成：' -ForegroundColor Green
Write-Host "  $setup ($size MB)"
Write-Host '双击运行安装程序即可；默认安装到 D:\CopyFullPath，不需要管理员权限。'
