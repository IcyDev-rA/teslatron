@echo off
setlocal
cd /d "%~dp0"

set "PORT=%~1"
if "%PORT%"=="" set "PORT=5173"
set "URL=http://localhost:%PORT%"

if not exist "pkg\teslatron_bg.wasm" (
    echo Prebuilt pkg\teslatron_bg.wasm not found. Running build.bat first...
    call "%~dp0build.bat"
    if errorlevel 1 exit /b 1
)

echo Serving Teslatron at %URL% ^(Close this window or press Ctrl+C to stop^)

set "PY_CMD="
py -3 --version >nul 2>&1
if not errorlevel 1 set "PY_CMD=py -3"
if "%PY_CMD%"=="" (
    python --version >nul 2>&1
    if not errorlevel 1 set "PY_CMD=python"
)

if not "%PY_CMD%"=="" (
    %PY_CMD% -c "import http.server, socketserver, sys, threading, webbrowser; port = int(sys.argv[1]); Handler = type('H', (http.server.SimpleHTTPRequestHandler,), {'extensions_map': {**http.server.SimpleHTTPRequestHandler.extensions_map, '.js': 'application/javascript', '.mjs': 'application/javascript', '.wasm': 'application/wasm'}}); socketserver.TCPServer.allow_reuse_address = True; httpd = socketserver.TCPServer(('', port), Handler); threading.Timer(0.4, webbrowser.open, [f'http://localhost:{port}']).start(); httpd.serve_forever()" "%PORT%"
    exit /b %ERRORLEVEL%
)

where npx >nul 2>&1
if not errorlevel 1 (
    start "" /b cmd /c "timeout /t 1 /nobreak >nul && start "" "%URL%""
    npx --yes serve -l "%PORT%" .
    exit /b %ERRORLEVEL%
)

echo.
echo [ERROR] Python 3 or Node.js ^(npx^) is required to serve Teslatron locally.
echo Install Python from https://www.python.org/downloads/ or Node.js from https://nodejs.org/
echo.
pause
exit /b 1
