@echo off
pwsh -NoProfile -ExecutionPolicy Bypass -File "%~dp0HumanRun.ps1"
exit /b %ERRORLEVEL%
