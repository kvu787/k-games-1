@echo off
rem Waits for a key if the program fails, so that a double-click shows why.
pwsh -NoProfile -ExecutionPolicy Bypass -File "%~dp0HumanRun.ps1" %* || pause
