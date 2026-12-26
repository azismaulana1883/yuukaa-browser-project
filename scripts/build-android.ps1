# Builds Rust JNI bridge (`cargo-ndk`), runs Kotlin unit tests, builds & verifies signed APK (`Azis Maulana (Yuukaa Developer)`).
param([switch]$SkipRust)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent

$env:CARGO_HOME = 'G:\rust\.cargo'
$env:RUSTUP_HOME = 'G:\rust\.rustup'
$env:PATH = "G:\rust\.cargo\bin;$env:PATH"
$env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"
$env:ANDROID_NDK_HOME = "$env:ANDROID_HOME\ndk\28.2.13676358"
$env:JAVA_HOME = 'G:\Android Studio\jbr'

if (-not $SkipRust) {
    Write-Host "=== [1/3] Building yuukaa-android-ffi (.so) via cargo-ndk ===" -ForegroundColor Cyan
    cargo ndk -t arm64-v8a -t x86_64 -o (Join-Path $root 'android\app\src\main\jniLibs') build --release -p yuukaa-android-ffi --manifest-path (Join-Path $root 'Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw "cargo-ndk failed" }
}

Write-Host "=== [2/3] Running Android unit tests & assembling signed release APK ===" -ForegroundColor Cyan
Push-Location (Join-Path $root 'android')
try {
    & .\gradlew.bat testDebugUnitTest assembleRelease --no-daemon
    if ($LASTEXITCODE -ne 0) { throw "Gradle build failed" }
} finally {
    Pop-Location
}

$apkSrc = Join-Path $root 'android\app\build\outputs\apk\release\app-release.apk'
$distDir = Join-Path $root 'dist'
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
$apkDst = Join-Path $distDir 'YuukaaBrowser-1.0.8-release.apk'
Copy-Item $apkSrc $apkDst -Force

Write-Host "=== [3/3] Verifying APK signature ===" -ForegroundColor Cyan
& "$env:ANDROID_HOME\build-tools\36.0.0\apksigner.bat" verify --verbose --print-certs $apkDst
if ($LASTEXITCODE -ne 0) { throw "apksigner verification failed" }

$hash = (Get-FileHash $apkDst -Algorithm SHA256).Hash.ToLower()
Write-Host "[DONE] APK ready: $apkDst (SHA-256: $hash)" -ForegroundColor Green
