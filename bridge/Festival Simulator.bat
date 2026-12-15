@echo off
title Festival Simulator
cd /d "%~dp0"

rem Se o Bridge ainda nao estiver nesta pasta, baixa do GitHub.
if not exist festival_bridge.py (
  echo Baixando o Festival Bridge do GitHub...
  powershell -NoProfile -Command "Invoke-WebRequest -Uri 'https://raw.githubusercontent.com/GabrielGLF/festival-simulator/main/bridge/festival_bridge.py' -OutFile 'festival_bridge.py'"
)

rem Abre o jogo no navegador (endereco fixo; F5 pega a versao nova).
start "" "https://gabrielglf.github.io/festival-simulator/"

echo.
echo Ligando o Festival Bridge... deixe esta janela aberta enquanto joga.
echo Para parar: aperte Ctrl+C ou feche a janela.
echo.
python festival_bridge.py
if errorlevel 1 py festival_bridge.py
echo.
echo O Bridge parou. Se apareceu algum erro acima, tira uma foto e manda pro Muse.
pause
