@echo off
setlocal EnableExtensions DisableDelayedExpansion

set "ROOT_DIR=%~dp0"
if "%ROOT_DIR:~-1%"=="\" set "ROOT_DIR=%ROOT_DIR:~0,-1%"
set "BIN_DIR=%ROOT_DIR%\bin"
if not exist "%BIN_DIR%\llbot" mkdir "%BIN_DIR%\llbot" 2>nul

rem Locate the CI-randomized CLI executable inside bin\ (never recurses into bin\llbot)
set "CLI_EXE="
for %%F in ("%BIN_DIR%\*.exe") do (
    if not defined CLI_EXE set "CLI_EXE=%%~fF"
)
if not defined CLI_EXE (
    if exist "%ROOT_DIR%\LuckyLillia.exe" set "CLI_EXE=%ROOT_DIR%\LuckyLillia.exe"
)
if not defined CLI_EXE (
    echo Error: CLI executable not found under "%BIN_DIR%".
    exit /b 1
)

"%CLI_EXE%" %*
exit /b %ERRORLEVEL%
