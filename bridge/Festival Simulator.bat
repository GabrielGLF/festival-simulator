@echo off
chcp 65001 >nul
title Festival Simulator
cd /d "%~dp0"
set "GAME_URL=https://gabrielglf.github.io/festival-simulator/"
set "HEALTH_URL=http://127.0.0.1:5001/health"

echo ============================================
echo   Festival Simulator
echo ============================================
echo.

rem --- 1) Se o Bridge ja estiver rodando, nao duplica: so abre o jogo.
powershell -NoProfile -Command "try { $r = Invoke-RestMethod -Uri '%HEALTH_URL%' -TimeoutSec 1; if ($r.ok) { exit 0 } else { exit 1 } } catch { exit 1 }"
if not errorlevel 1 (
  echo O Festival Bridge ja esta rodando. Abrindo o jogo...
  start "" "%GAME_URL%"
  timeout /t 2 /nobreak >nul
  exit /b 0
)

rem --- 2) Acha o Python (python ou py). Sem Python, explica e para.
set "PY="
where python >nul 2>nul && set "PY=python"
if not defined PY (
  where py >nul 2>nul && set "PY=py"
)
if not defined PY (
  echo Nao achei o Python neste PC.
  echo Instala em https://www.python.org/downloads/ marcando
  echo "Add python.exe to PATH" e abre este arquivo de novo.
  echo.
  pause
  exit /b 1
)

rem --- 3) Baixa o Bridge so se ele nao estiver nesta pasta.
rem     Depois disso ele se atualiza sozinho pelo GitHub.
if not exist festival_bridge.py (
  echo Baixando o Festival Bridge do GitHub...
  powershell -NoProfile -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -Uri 'https://raw.githubusercontent.com/GabrielGLF/festival-simulator/main/bridge/festival_bridge.py' -OutFile 'festival_bridge.py'"
  if not exist festival_bridge.py (
    echo Nao consegui baixar o Bridge. Confere a internet e tenta de novo.
    pause
    exit /b 1
  )
)

rem --- 4) Liga o Bridge minimizado e em prioridade baixa:
rem     ele trabalha em segundo plano sem pesar no PC nem no VirtualDJ.
echo Ligando o Festival Bridge em segundo plano...
start "Festival Bridge" /min /belownormal %PY% festival_bridge.py

rem --- 5) Espera ele responder (max ~15 s) e abre o jogo.
set /a TRIES=0
:wait_bridge
powershell -NoProfile -Command "try { $r = Invoke-RestMethod -Uri '%HEALTH_URL%' -TimeoutSec 1; if ($r.ok) { exit 0 } else { exit 1 } } catch { exit 1 }"
if not errorlevel 1 goto bridge_ok
set /a TRIES+=1
if %TRIES% geq 15 goto bridge_slow
timeout /t 1 /nobreak >nul
goto wait_bridge

:bridge_slow
echo O Bridge esta demorando pra responder, mas vou abrir o jogo mesmo assim.
echo Se a fonte ficar em "demo", confere a janela minimizada "Festival Bridge".
goto open_game

:bridge_ok
echo Bridge pronto!

:open_game
echo Abrindo o jogo no navegador...
start "" "%GAME_URL%"
echo.
echo Pronto! O Bridge ficou minimizado na barra de tarefas.
echo Pra parar ele: clica com o botao direito na janela
echo "Festival Bridge" e fecha, ou abre ela e aperta Ctrl+C.
timeout /t 4 /nobreak >nul
exit /b 0
