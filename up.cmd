@echo off
rem Gop ban moi roi day ma nguon len GitHub. Chay lai luc nao cung duoc. Dung sh co san trong Git cho Windows.
chcp 65001 >nul
cd /d "%~dp0"
set "sh="
for /f "delims=" %%g in (where git 2^>nul) do if not defined sh if exist "%%~dpg..\bin\sh.exe" set "sh=%%~dpg..\bin\sh.exe"
if not defined sh if exist "%ProgramFiles%\Git\bin\sh.exe" set "sh=%ProgramFiles%\Git\bin\sh.exe"
if not defined sh (
  echo May chua co Git. Cai o https://git-scm.com/downloads roi chay lai.
  pause
  exit /b 1
)
"%sh%" ./up.sh %*
set code=%errorlevel%
pause
exit /b %code%
