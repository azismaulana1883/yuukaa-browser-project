# Creates a dedicated Authenticode Code Signing certificate for Yuukaa Browser
# Subject: CN=Azis Maulana (Yuukaa Developer)
# EKU:     Code Signing (1.3.6.1.5.5.7.3.3)
# Stored safely OUTSIDE the git repository in %USERPROFILE%\.yuukaa-signing\
$ErrorActionPreference = 'Stop'

$signDir = Join-Path $env:USERPROFILE '.yuukaa-signing'
New-Item -ItemType Directory -Path $signDir -Force | Out-Null

$pfxPath = Join-Path $signDir 'yuukaa-browser-codesign.pfx'
$cerPath = Join-Path $signDir 'yuukaa-browser-codesign.cer'
$passFile = Join-Path $signDir 'pfx.pass.dpapi'

if (Test-Path $pfxPath) {
    Write-Host "Certificate already exists at $pfxPath" -ForegroundColor Yellow
    exit 0
}

# Generate a strong random password and protect it with Windows DPAPI (CurrentUser scope)
$bytes = New-Object byte[] 32
[System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
$plainPass = [Convert]::ToBase64String($bytes)
$secPass = ConvertTo-SecureString -String $plainPass -AsPlainText -Force
$secPass | ConvertFrom-SecureString | Set-Content -Path $passFile -Encoding ASCII

$cert = New-SelfSignedCertificate `
    -Type CodeSigningCert `
    -Subject 'CN=Azis Maulana (Yuukaa Developer), O=Yuukaa Developer, C=ID' `
    -FriendlyName 'Yuukaa Browser Code Signing' `
    -CertStoreLocation 'Cert:\CurrentUser\My' `
    -HashAlgorithm 'SHA256' `
    -KeyAlgorithm 'RSA' `
    -KeyLength 3072 `
    -NotAfter (Get-Date).AddYears(5)

Export-PfxCertificate -Cert $cert -FilePath $pfxPath -Password $secPass | Out-Null
Export-Certificate -Cert $cert -FilePath $cerPath -Type CERT | Out-Null

Write-Host "[OK] Created Yuukaa Browser Code Signing certificate:" -ForegroundColor Green
Write-Host "     Subject   : $($cert.Subject)"
Write-Host "     Thumbprint: $($cert.Thumbprint)"
Write-Host "     Valid To  : $($cert.NotAfter)"
Write-Host "     PFX       : $pfxPath"
Write-Host "     CER       : $cerPath"
Write-Host "     (Password encrypted with Windows DPAPI at $passFile)"
Write-Host ""
Write-Host "Tip: To trust this self-signed certificate on THIS PC (for local SmartScreen/signtool /pa verification),"
Write-Host "run: Import-Certificate -FilePath '$cerPath' -CertStoreLocation 'Cert:\CurrentUser\Root'"
