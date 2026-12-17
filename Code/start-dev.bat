@echo off
title ECLocalCRM — Development Launcher
set PATH=%PATH%;C:\nvm4w\nodejs;%USERPROFILE%\.cargo\bin
cd /d "%~dp0"
echo Starting ECLocalCRM Rust Core DAL Server on http://127.0.0.1:3721 ...
start "ECLocalCRM Backend (ec-crm)" target\debug\ec-crm.exe --env development serve --port 3721
cd /d "%~dp0\frontend"
echo Starting ECLocalCRM Frontend UI on http://127.0.0.1:5173 ...
start "" http://127.0.0.1:5173
npm run dev
