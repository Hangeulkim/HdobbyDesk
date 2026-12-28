@echo off
setlocal
set "HDOBBY_SETUP_EXE=%~dp0hdobbydesk.exe"
if not exist "%HDOBBY_SETUP_EXE%" exit /b 1
echo This installs the Amyuni USB Mobile Monitor driver once on this PC.
echo Read usbmmidd_v2\License.txt first. The vendor warns that ads may appear.
choice /C YN /M "Install the driver"
if errorlevel 2 exit /b 0
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command "Start-Process -FilePath $env:HDOBBY_SETUP_EXE -ArgumentList '--install-virtual-display' -Verb RunAs -Wait"
