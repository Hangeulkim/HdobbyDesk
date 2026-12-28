param([Parameter(Mandatory)][string]$Bundle)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $Bundle).Path
$temp = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $temp | Out-Null
$zip = Join-Path $temp 'driver.zip'
Invoke-WebRequest 'https://github.com/rustdesk-org/rdev/releases/download/usbmmidd_v2/usbmmidd_v2.zip' -OutFile $zip
if ((Get-FileHash $zip).Hash -ne '629B51E9944762BAE73948171C65D09A79595CF4C771A82EBC003FBBA5B24F51') {
    throw 'Unexpected Amyuni archive'
}
Expand-Archive -LiteralPath $zip -DestinationPath $temp
$src = Join-Path $temp 'usbmmidd_v2'
$dest = Join-Path $root 'usbmmidd_v2'
foreach ($file in 'usbmmidd.cat', 'x64\usbmmIdd.dll') {
    $sig = Get-AuthenticodeSignature -LiteralPath (Join-Path $src $file)
    if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notlike 'CN=Microsoft Windows Hardware Compatibility Publisher,*') {
        throw "Invalid Microsoft driver signature for $file"
    }
}
New-Item -ItemType Directory -Path (Join-Path $dest 'x64') -Force | Out-Null
foreach ($file in 'usbmmIdd.inf', 'usbmmidd.cat', 'x64\usbmmIdd.dll', 'License.txt') {
    Copy-Item -LiteralPath (Join-Path $src $file) -Destination (Join-Path $dest $file)
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Setup-Virtual-Display.cmd') -Destination $root
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\docs\HEADLESS_WINDOWS.md') -Destination $root
