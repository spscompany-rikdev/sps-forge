@echo off
title Create SPS Forge Desktop Shortcut
set "EXE_DIR=%~dp0"
set "EXE_PATH=%EXE_DIR%sps_forge_native.exe"
set "ICO_PATH=%EXE_DIR%assets\sps_forge.ico"
if not exist "%EXE_PATH%" (
    echo [SPS Forge] Place this script in the same folder as sps_forge_native.exe
    pause
    exit /b 1
)
powershell -NoProfile -Command "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut([Environment]::GetFolderPath('Desktop') + '\SPS Forge.lnk'); $s.TargetPath = '%EXE_PATH%'; $s.WorkingDirectory = '%EXE_DIR%'; if (Test-Path '%ICO_PATH%') { $s.IconLocation = '%ICO_PATH%,0' }; $s.Description = 'SPS Forge Pure Native GPU AI Studio'; $s.Save()"
echo [SPS Forge] Desktop shortcut created successfully!
pause
