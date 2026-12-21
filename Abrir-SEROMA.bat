@echo off
cd /d "%~dp0"
if exist "src-tauri\target\release\seroma.exe" (
    start "" "src-tauri\target\release\seroma.exe"
) else if exist "src-tauri\target\debug\seroma.exe" (
    start "" "src-tauri\target\debug\seroma.exe"
) else (
    echo Executavel seroma.exe nao encontrado. Rode: npm run tauri build
    pause
)
