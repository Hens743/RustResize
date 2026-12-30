@echo off
setlocal
echo ============================================
echo   RustResize — Standalone Windows 11 Build
echo ============================================
echo.

where cargo >nul 2>nul
if %ERRORLEVEL% NEQ 0 (
    echo [ERROR] Rust/Cargo was not found in PATH.
    echo Install Rust from https://rustup.rs and re-run this script.
    pause
    exit /b 1
)

echo Building optimized standalone release executable...
cargo build --release
if %ERRORLEVEL% NEQ 0 (
    echo [ERROR] Build failed. Check the compiler output above.
    pause
    exit /b 1
)

if not exist dist mkdir dist
copy /Y target\release\RustResize.exe dist\RustResize.exe >nul

echo.
echo [SUCCESS] Standalone executable ready at:
echo   %CD%\dist\RustResize.exe
echo.
echo You can move dist\RustResize.exe anywhere on Windows 11 — no DLLs required.
pause
