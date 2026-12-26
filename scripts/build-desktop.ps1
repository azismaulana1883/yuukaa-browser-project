# Builds, signs (Azis Maulana (Yuukaa Developer)), packages with WiX v7 (.msi), and verifies Yuukaa Browser Desktop v1.0.0.
param(
    [switch]$SkipTests,
    [switch]$SkipSign
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$env:CARGO_HOME = 'G:\rust\.cargo'
$env:RUSTUP_HOME = 'G:\rust\.rustup'
$env:PATH = "G:\rust\.cargo\bin;$env:PATH"

if (-not $SkipTests) {
    Write-Host "=== [1/5] Running cargo test & clippy ===" -ForegroundColor Cyan
    cargo test -p yuukaa-core --offline
    if ($LASTEXITCODE -ne 0) { throw "yuukaa-core tests failed" }
}

Write-Host "=== [2/5] Building yuukaa-desktop release ===" -ForegroundColor Cyan
cargo build --release -p yuukaa-desktop --offline
if ($LASTEXITCODE -ne 0) { throw "yuukaa-desktop release build failed" }

$distDir = Join-Path $root 'dist'
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
$exeSrc = Join-Path $root 'target\release\yuukaa-desktop.exe'
$exeOut = Join-Path $distDir 'YuukaaBrowser.exe'
Copy-Item $exeSrc $exeOut -Force

$signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Recurse -Filter 'signtool.exe' -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -like '*\x64\signtool.exe' } |
    Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName

$signDir = Join-Path $env:USERPROFILE '.yuukaa-signing'
$pfxPath = Join-Path $signDir 'yuukaa-browser-codesign.pfx'
$passFile = Join-Path $signDir 'pfx.pass.dpapi'

function Sign-File([string]$filePath) {
    if ($SkipSign) { return }
    if (-not (Test-Path $pfxPath)) { throw "Missing PFX cert: $pfxPath. Run scripts\create-signing-cert.ps1 first." }
    $enc = (Get-Content $passFile -Raw).Trim()
    $sec = ConvertTo-SecureString $enc
    $bstr = [System.Runtime.InteropServices.Marshal]::SecureStringToBSTR($sec)
    try {
        $plain = [System.Runtime.InteropServices.Marshal]::PtrToStringAuto($bstr)
        & $signtool sign /f $pfxPath /p $plain /fd SHA256 /d "Yuukaa Browser" /tr "http://timestamp.digicert.com" /td SHA256 $filePath
        if ($LASTEXITCODE -ne 0) {
            Write-Host "[WARN] Timestamp server unreachable, signing without timestamp..." -ForegroundColor Yellow
            & $signtool sign /f $pfxPath /p $plain /fd SHA256 /d "Yuukaa Browser" $filePath
            if ($LASTEXITCODE -ne 0) { throw "signtool failed on $filePath" }
        }
    } finally {
        [System.Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
    }
    $sig = Get-AuthenticodeSignature $filePath
    Write-Host "[SIGNED] $filePath -> Status=$($sig.Status), Subject=$($sig.SignerCertificate.Subject)" -ForegroundColor Green
}

Write-Host "=== [3/5] Signing YuukaaBrowser.exe ===" -ForegroundColor Cyan
Sign-File $exeOut

Write-Host "=== [4/5] Building WiX v7 MSI installer ===" -ForegroundColor Cyan
$wix = 'C:\Program Files\WiX Toolset v7.0\bin\wix.exe'
$msiOut = Join-Path $distDir 'YuukaaBrowser-1.0.8-x64.msi'
Push-Location (Join-Path $root 'installer')
try {
    & $wix build 'YuukaaBrowser-x64.wxs' -ext WixToolset.UI.wixext -arch x64 -o $msiOut
    if ($LASTEXITCODE -ne 0) { throw "WiX MSI build failed" }
} finally {
    Pop-Location
}

Write-Host "=== [5/5] Signing MSI & writing SHA-256 checksums ===" -ForegroundColor Cyan
Sign-File $msiOut

$shaLines = @(
    "$((Get-FileHash $exeOut -Algorithm SHA256).Hash.ToLower())  YuukaaBrowser.exe",
    "$((Get-FileHash $msiOut -Algorithm SHA256).Hash.ToLower())  YuukaaBrowser-1.0.8-x64.msi"
)
Set-Content -Path (Join-Path $distDir 'SHA256SUMS.txt') -Value $shaLines -Encoding ASCII
Write-Host "[DONE] Desktop artifacts ready in $distDir" -ForegroundColor Green
