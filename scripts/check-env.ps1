# Pre-flight Environment Check for Yuukaa Browser v1.0.0 (Windows 10/11 + Rust + WiX + Android)
$ErrorActionPreference = 'Stop'

Write-Host "=== Yuukaa Browser Environment Check ===" -ForegroundColor Cyan

# 1. Rust & Cargo
$cargoBin = 'G:\rust\.cargo\bin'
if (Test-Path "$cargoBin\rustc.exe") {
    $env:CARGO_HOME = 'G:\rust\.cargo'
    $env:RUSTUP_HOME = 'G:\rust\.rustup'
    $env:PATH = "$cargoBin;$env:PATH"
}
$rustc = & rustc --version
Write-Host "[OK] $rustc" -ForegroundColor Green

$targets = & rustup target list --installed
foreach ($t in @('x86_64-pc-windows-msvc', 'aarch64-linux-android', 'x86_64-linux-android')) {
    if ($targets -contains $t) {
        Write-Host "[OK] Target installed: $t" -ForegroundColor Green
    } else {
        Write-Host "[WARN] Missing Rust target: $t" -ForegroundColor Yellow
    }
}

# 2. Windows OS Build & WebView2 Runtime
$osBuild = [System.Environment]::OSVersion.Version.Build
if ($osBuild -ge 22000) {
    Write-Host "[OK] Windows 11 (Build $osBuild) — Mica/Glass enabled" -ForegroundColor Green
} elseif ($osBuild -ge 19041) {
    Write-Host "[OK] Windows 10 (Build $osBuild) — Frosted fallback active" -ForegroundColor Green
} else {
    Write-Host "[WARN] Older Windows build ($osBuild)" -ForegroundColor Yellow
}

$wv2Keys = @(
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
    'HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
    'HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
)
$wv2Ver = $null
foreach ($k in $wv2Keys) {
    if (Test-Path $k) {
        $v = (Get-ItemProperty -Path $k -Name 'pv' -ErrorAction SilentlyContinue).pv
        if ($v -and $v -ne '0.0.0.0') { $wv2Ver = $v; break }
    }
}
if ($wv2Ver) {
    Write-Host "[OK] WebView2 Runtime: $wv2Ver" -ForegroundColor Green
} else {
    Write-Host "[ERROR] WebView2 Runtime not found!" -ForegroundColor Red
}

# 3. WiX v7 & SignTool
$wix = 'C:\Program Files\WiX Toolset v7.0\bin\wix.exe'
if (Test-Path $wix) {
    Write-Host "[OK] WiX Toolset: $(& $wix --version)" -ForegroundColor Green
} else {
    Write-Host "[ERROR] WiX v7 not found at $wix" -ForegroundColor Red
}

$signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Recurse -Filter 'signtool.exe' -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -like '*\x64\signtool.exe' } |
    Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
if ($signtool) {
    Write-Host "[OK] SignTool: $signtool" -ForegroundColor Green
} else {
    Write-Host "[ERROR] signtool.exe not found" -ForegroundColor Red
}

# 4. Android SDK / NDK / Java JDK mismatch guard
$sdk = "$env:LOCALAPPDATA\Android\Sdk"
if (Test-Path "$sdk\ndk") {
    $ndk = Get-ChildItem "$sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty Name
    Write-Host "[OK] Android NDK: $ndk" -ForegroundColor Green
} else {
    Write-Host "[WARN] Android NDK missing" -ForegroundColor Yellow
}

$sysJava = (cmd /c "java -version 2>&1" | Select-Object -First 1)
Write-Host "[INFO] System Java: $sysJava" -ForegroundColor Cyan
$jbr = 'G:\Android Studio\jbr\bin\java.exe'
if (Test-Path $jbr) {
    $jbrVer = (cmd /c "`"$jbr`" -version 2>&1" | Select-Object -First 1)
    Write-Host "[INFO] Android Studio JBR: $jbrVer" -ForegroundColor Cyan
    Write-Host "[NOTE] Gradle project pins jvmToolchain/sourceCompatibility=17 for Win10/11 JDK compatibility." -ForegroundColor Yellow
}
