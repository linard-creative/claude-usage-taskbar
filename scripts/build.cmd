@echo off
rem Build the release app without starting it, and copy it to the output folder.
cd /d "%~dp0.."
rem A running copy locks the exe, so the build could not replace it.
taskkill /im claude-usage-tray.exe /f >nul 2>&1
echo Building (first build takes a few minutes)...
cargo build --release || (
  echo Build failed - see the errors above.
  pause
  exit /b 1
)
if not exist output mkdir output
copy /y target\release\claude-usage-tray.exe output\ >nul || (
  echo Couldn't copy the app to the output folder.
  pause
  exit /b 1
)
echo.
echo Done: output\claude-usage-tray.exe
pause
