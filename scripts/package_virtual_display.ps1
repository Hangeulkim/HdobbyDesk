param([Parameter(Mandatory)][string]$Bundle)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Bundle).Path
$temp = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $temp | Out-Null
foreach ($legacy in 'usbmmidd_v2', 'mttvdd') {
    if (Test-Path -LiteralPath (Join-Path $root $legacy)) {
        throw 'Legacy driver detected. Build into a clean directory.'
    }
}
$msi = Join-Path $temp 'zerovdd-0.1.5-x64.msi'
Invoke-WebRequest 'https://github.com/zerovdd/zerovdd/releases/download/v0.1.5/zerovdd-0.1.5-x64.msi' -OutFile $msi
if ((Get-FileHash $msi).Hash -ne '769FE1D2C927AD1AF2FC8C8E10824BED45CD481EAC66A09DAFC72135A5BC8E6C') {
    throw 'Unexpected ZeroVDD installer'
}
$sig = Get-AuthenticodeSignature -LiteralPath $msi
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notlike 'CN=Preston Peranich,*') {
    throw 'Invalid ZeroVDD publisher signature'
}
$license = Join-Path $temp 'License.txt'
Invoke-WebRequest 'https://raw.githubusercontent.com/zerovdd/zerovdd/00711f3f3e33ffb2089344f8fb3ceef79ab55c7f/LICENSE' -OutFile $license
if ((Get-FileHash $license).Hash -ne '4B148CB2746B9446BAD0A3B4215D6627A0B366AF09D94B9220F20648D1DE4FF8') {
    throw 'Unexpected ZeroVDD license'
}
$dest = Join-Path $root 'zerovdd'
New-Item -ItemType Directory -Path $dest -Force | Out-Null
Copy-Item -LiteralPath $msi, $license -Destination $dest
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Setup-Virtual-Display.cmd') -Destination $root
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\docs\HEADLESS_WINDOWS.md') -Destination $root
