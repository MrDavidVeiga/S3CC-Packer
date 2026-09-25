@echo off
setlocal enabledelayedexpansion

color 0A
SET "CCDIR=%USERPROFILE%\Documents\Electronic Arts\The Sims 3\Mods\Packages"

if "%~1"=="" (
    echo Arraste um arquivo .package sobre este .bat.
    pause
    exit /b
)

set "LISTA=%~n1_cc_list.txt"

echo =========================================
echo GERANDO LISTA DE CC
echo =========================================
"%~dp0find_merged_cc.exe" "%~1" "%CCDIR%" > "%LISTA%"

echo =========================================
echo LISTA GERADA:
type "%LISTA%"
echo =========================================

:: ===== Cria pasta destino =====
set "DESTINO=%~dp0SIMS CC"
if not exist "%DESTINO%" mkdir "%DESTINO%"

:: ===== Loop para copiar arquivos =====
for /f "usebackq delims=" %%a in ("%LISTA%") do (
    set "ARQUIVO=%%a"
    set "ARQUIVO=!ARQUIVO:"=!"  :: remove aspas extras
    :: Procura o arquivo ignorando espaços e caracteres especiais
    for /r "%CCDIR%" %%f in (*) do (
        if /i "%%~nxf"=="!ARQUIVO!" (
            echo Copiando: "%%f"
            copy "%%f" "%DESTINO%\%%~nxf" /Y >nul
        )
    )
)

:: ===== Compactar =====
set "ZIPFILE=%~dp0SIMS_CC.zip"
if exist "%ZIPFILE%" del "%ZIPFILE%"
powershell -Command "Compress-Archive -Path '%DESTINO%\*' -DestinationPath '%ZIPFILE%'"

:: ===== Limpa pasta =====
if exist "%ZIPFILE%" (
    rd /s /q "%DESTINO%"
    echo Arquivos copiados e compactados com sucesso!
) else (
    echo Erro ao compactar.
)

pause