# 打包脚本：编译 release 版 exe 并输出到 dist 目录，双击 exe 后点「安装到右键菜单」即可使用
# 用法：powershell -ExecutionPolicy Bypass -File .\scripts\package-windows.ps1 [-NoZip]
param([switch]$NoZip)

$ErrorActionPreference = 'Stop'
# 脚本在 scripts 子目录，切到仓库根目录，保证 Cargo.toml 和 target/dist 路径不变
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# 版本号从 Cargo.toml 读取，避免脚本里手写版本号与包版本漂移
$versionLine = Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionLine) { throw '无法从 Cargo.toml 读取 version' }
$version = $versionLine.Matches[0].Groups[1].Value

Write-Host "正在编译 release（v$version）..."
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'cargo build --release 失败' }

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null

# 固定输出文件名为 CopyFullPath.exe：注册表里记录的是 exe 绝对路径，名字稳定便于后续直接替换升级
$source = Join-Path $root 'target\release\copy-full-path.exe'
$target = Join-Path $dist 'CopyFullPath.exe'
Copy-Item -LiteralPath $source -Destination $target -Force

$zip = Join-Path $dist "CopyFullPath-$version-win64.zip"
if (-not $NoZip) {
    # 刚复制出的 exe 可能被杀毒软件短暂扫描占用，压缩失败时重试几次
    for ($i = 1; $i -le 5; $i++) {
        try {
            Compress-Archive -LiteralPath $target -DestinationPath $zip -Force
            break
        } catch {
            if ($i -eq 5) { throw }
            Start-Sleep -Milliseconds 400
        }
    }
}

$size = [math]::Round((Get-Item -LiteralPath $target).Length / 1MB, 2)
Write-Host ''
Write-Host '打包完成：' -ForegroundColor Green
Write-Host "  exe: $target ($size MB)"
if (-not $NoZip) { Write-Host "  zip: $zip" }
Write-Host '安装：双击 dist\CopyFullPath.exe，点击「安装到右键菜单」即可，无需管理员权限。'
