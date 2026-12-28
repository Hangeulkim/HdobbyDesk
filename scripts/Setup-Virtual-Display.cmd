@echo off
setlocal
set "HDOBBY_SETUP_EXE=%~dp0hdobbydesk.exe"
if not exist "%HDOBBY_SETUP_EXE%" exit /b 1
echo Install ZeroVDD driver and service on Windows 11 22H2 or later.
echo See zerovdd\License.txt for license terms.
choice /C YN /M "Install the driver"
if errorlevel 2 exit /b 0
"%HDOBBY_SETUP_EXE%" --install-virtual-display
