@echo off
rem I collegamenti FT8 e FT4 della radio in un file ADIF, in questa cartella. La radio viene solo letta.
cd /d "%~dp0"
python tools\adif.py %*
echo.
pause
