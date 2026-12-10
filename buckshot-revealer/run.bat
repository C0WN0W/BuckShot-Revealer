@echo off
cd /d "%~dp0"
echo BuckShot Revealer: building (first run takes a few seconds) ...
cargo run --release -- %*
echo.
echo exited. press any key to close.
pause >nul
