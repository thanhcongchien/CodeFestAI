<#
.SYNOPSIS
    Chuẩn bị WSL2 + build bot Rust BOTfest sau khi đã reboot.

.DESCRIPTION
    Windows trên máy này bật Smart App Control (VerifiedAndReputablePolicyState = 1),
    chặn mọi file không ký số — gồm rust-lld (linker) nên KHÔNG build được Rust
    trên Windows. Binary Linux trong WSL2 không chịu chính sách đó.

    Script này:
      1. Kiểm tra đã reboot chưa (VirtualMachinePlatform cần reboot).
      2. Cài distro Ubuntu nếu chưa có (chế độ root, không hỏi user).
      3. Chạy tools/wsl/setup.sh bên trong WSL: cài Rust, Node, build, test.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\wsl\setup-windows.ps1
#>

[CmdletBinding()]
param(
    [string]$Distro = 'Ubuntu',
    [string]$WinProject = 'D:\UnityProjects\CodeFest2026'
)

$ErrorActionPreference = 'Stop'

function Say($m) { Write-Host "`n== $m ==" -ForegroundColor Cyan }
function Ok($m)  { Write-Host "  OK  $m" -ForegroundColor Green }
function Warn($m){ Write-Host "  !   $m" -ForegroundColor Yellow }
function Die($m) { Write-Host "  X   $m" -ForegroundColor Red; exit 1 }

# ---------------------------------------------------------------------------
Say '1. Kiem tra reboot'
# ---------------------------------------------------------------------------
$pending = Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending'
$vm = Get-Service vmcompute -ErrorAction SilentlyContinue

if ($pending -or -not $vm) {
    Warn 'VirtualMachinePlatform chua co hieu luc.'
    Write-Host ''
    Write-Host '  Can KHOI DONG LAI MAY roi chay lai script nay:' -ForegroundColor Yellow
    Write-Host '    shutdown /r /t 0' -ForegroundColor White
    Write-Host ''
    exit 2
}
Ok "vmcompute: $($vm.Status)"

# ---------------------------------------------------------------------------
Say '2. Kiem tra WSL'
# ---------------------------------------------------------------------------
$wslVer = (wsl --version 2>&1 | Out-String) -replace "`0", ''
Write-Host ($wslVer.Trim() -split "`n" | Select-Object -First 3 | Out-String)
Ok 'WSL san sang'

# ---------------------------------------------------------------------------
Say '3. Cai distro neu chua co'
# ---------------------------------------------------------------------------
$list = (wsl -l -q 2>&1 | Out-String) -replace "`0", ''
$installed = $list -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ }

if ($installed -contains $Distro) {
    Ok "$Distro da cai"
} else {
    Write-Host "  Dang cai $Distro (co the mat vai phut)..."
    wsl --install -d $Distro --no-launch 2>&1 | Out-Null

    # Ubuntu OOBE hoi username neu launch thuong. Dung che do root de khong hoi.
    $launcher = Get-Command ubuntu.exe -ErrorAction SilentlyContinue
    if (-not $launcher) {
        $launcher = Get-Command "${Distro}.exe" -ErrorAction SilentlyContinue
    }
    if ($launcher) {
        & $launcher.Source install --root 2>&1 | Out-Null
    } else {
        # Fallback: import rootfs truc tiep, khong qua OOBE.
        Write-Host '  Khong thay launcher, thu khoi dong voi -u root...'
        wsl -d $Distro -u root -e true 2>&1 | Out-Null
    }

    $list2 = (wsl -l -q 2>&1 | Out-String) -replace "`0", ''
    if (($list2 -split "`r?`n" | ForEach-Object { $_.Trim() }) -notcontains $Distro) {
        Die "Cai $Distro that bai. Thu: wsl --install -d $Distro"
    }
    Ok "$Distro da cai"
}

# ---------------------------------------------------------------------------
Say '4. Cai goi phu tro trong WSL'
# ---------------------------------------------------------------------------
wsl -d $Distro -u root -e bash -lc "apt-get update -qq && apt-get install -y -qq rsync sudo >/dev/null 2>&1"
if ($LASTEXITCODE -ne 0) { Warn 'apt-get co loi, tiep tuc...' } else { Ok 'rsync, sudo' }

# ---------------------------------------------------------------------------
Say '5. Chay setup.sh (Rust + Node + build + test)'
# ---------------------------------------------------------------------------
$script = ($WinProject -replace '\\', '/') -replace '^([A-Za-z]):', '/mnt/$1'
$script = $script.ToLower() -replace '^/mnt/([a-z])', '/mnt/$1'
$scriptPath = "$script/tools/wsl/setup.sh"

Write-Host "  Chay: $scriptPath"
wsl -d $Distro -u root -e bash -lc "bash '$scriptPath'"
if ($LASTEXITCODE -ne 0) { Die 'setup.sh that bai — xem log o tren' }

# ---------------------------------------------------------------------------
Say 'XONG'
# ---------------------------------------------------------------------------
Write-Host @"

Chay 2 bot tu dau (3 terminal WSL):

  wsl -d $Distro
  cd /mnt/d/UnityProjects/CodeFest2026/BOTfest-LuyenTap-v1.0.5 && node server.js --auto

  # terminal khac
  wsl -d $Distro
  cd ~/CodeFestAI && ./target/release/CodeFestAI --host 127.0.0.1 --team "Doi A" --verbose

Xem tran tren browser Windows: http://localhost:8090

"@ -ForegroundColor Green
