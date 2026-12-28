param([Parameter(Mandatory)][string]$Bundle)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Bundle).Path
$temp = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $temp | Out-Null
$zip = Join-Path $temp 'driver.zip'
if (Test-Path -LiteralPath (Join-Path $root 'usbmmidd_v2')) {
    throw 'Legacy driver detected. Build into a clean directory.'
}
Invoke-WebRequest 'https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/download/26.12.3/VirtualDisplayDriver-x64.Driver.Only.zip' -OutFile $zip
if ((Get-FileHash $zip).Hash -ne '9238068C6288E05445381E7BFB111D71E1A554D44F5F9293D5156D181C83C066') {
    throw 'Unexpected Virtual Display Driver archive'
}
$src = Join-Path $temp 'driver'
Expand-Archive -LiteralPath $zip -DestinationPath $src
$license = Join-Path $src 'License.txt'
Invoke-WebRequest 'https://raw.githubusercontent.com/VirtualDrivers/Virtual-Display-Driver/baae153a41ab5f2fae47a29268456116ecc12599/LICENSE' -OutFile $license
if ((Get-FileHash $license).Hash -ne 'C2285C867DDC9B88F43B4F8FA2C77A9EEC66207166C1217B37353A2CCD62AC03') {
    throw 'Unexpected MIT license'
}
$dest = Join-Path $root 'mttvdd'
foreach ($file in 'MttVDD.cat', 'MttVDD.dll') {
    $sig = Get-AuthenticodeSignature -LiteralPath (Join-Path $src $file)
    if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notlike 'CN=SignPath Foundation,*') {
        throw "Invalid driver signature for $file"
    }
}
New-Item -ItemType Directory -Path $dest -Force | Out-Null
foreach ($file in 'MttVDD.inf', 'MttVDD.cat', 'MttVDD.dll', 'License.txt') {
    Copy-Item -LiteralPath (Join-Path $src $file) -Destination (Join-Path $dest $file)
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Setup-Virtual-Display.cmd') -Destination $root
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\docs\HEADLESS_WINDOWS.md') -Destination $root
