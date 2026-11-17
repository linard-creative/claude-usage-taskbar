@echo off
rem Build the release app and start it in the tray. "test-app stop" quits it.
cd /d "%~dp0.."
taskkill /im claude-usage-tray.exe /f >nul 2>&1
if /i "%~1"=="stop" (
  echo Stopped.
  exit /b 0
)
echo Building (first build takes a few minutes)...
cargo build --release || (
  echo Build failed - see the errors above.
  pause
  exit /b 1
)
start "" "target\release\claude-usage-tray.exe"
echo.
echo Started. Look for the icon near the clock (it may be behind the ^^ arrow).
echo What to check: docs\milestone.md, section "Your checks".
echo To stop: right-click the icon, Quit - or run: scripts\test-app.cmd stop
pause
