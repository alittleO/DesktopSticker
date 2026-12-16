@echo off
setlocal
cd /d "%~dp0"
if exist "DesktopSticker.exe" (
    start "" "%~dp0DesktopSticker.exe"
    exit /b 0
)
if exist "target\release\DesktopSticker.exe" (
    start "" "%~dp0target\release\DesktopSticker.exe"
    exit /b 0
)
echo DesktopSticker.exe missing. Build with: cargo build --release --locked
pause
exit /b 1
