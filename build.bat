@echo off
setlocal
cd /d "%~dp0"

where cargo >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Rust ^(cargo^) not found. Install it from https://rustup.rs/ and reopen your terminal.
    goto :fail
)

where wasm-bindgen >nul 2>&1
if errorlevel 1 (
    echo [ERROR] wasm-bindgen CLI not found.
    echo Install the matching version with:
    echo   cargo install wasm-bindgen-cli --version 0.2.130 --locked
    goto :fail
)

where rustup >nul 2>&1
if not errorlevel 1 (
    rustup target list --installed | findstr /x /c:"wasm32-unknown-unknown" >nul 2>&1
    if errorlevel 1 (
        echo Adding wasm32-unknown-unknown Rust target...
        rustup target add wasm32-unknown-unknown
        if errorlevel 1 goto :fail
    )
)

echo Building Teslatron ^(Rust -^> WebAssembly^)...
cargo build --target wasm32-unknown-unknown --release
if errorlevel 1 goto :fail

echo Generating wasm-bindgen web bindings in .\pkg...
wasm-bindgen --target web --out-dir pkg --no-typescript target\wasm32-unknown-unknown\release\teslatron.wasm
if errorlevel 1 goto :fail

echo.
echo Done! Output written to .\pkg\teslatron_bg.wasm
echo Run launch.bat to play Teslatron in your browser.
call :maybe_pause
exit /b 0

:fail
echo.
echo Build failed.
call :maybe_pause
exit /b 1

:maybe_pause
echo %CMDCMDLINE% | find /i "/c" >nul
if not errorlevel 1 pause
exit /b 0
