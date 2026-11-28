# Prueba el gancho del instalador de Tauri (tauri/src-tauri/windows/hooks.nsh)
# sin tocar el launcher real: arma una instalación Electron falsa en una carpeta
# temporal, con una clave de registro de prueba, compila un instalador mínimo
# que solo ejecuta el gancho y comprueba qué se borró y qué se conservó.
#
# Uso (desde la raíz del repositorio):
#   powershell -File tools/puente/prueba-gancho.ps1
# Necesita el NSIS que descarga Tauri (%LOCALAPPDATA%\tauri\NSIS).
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$makensis = "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe"
if (-not (Test-Path $makensis)) { throw "No se encuentra makensis: $makensis" }
$gancho = "$raiz\tauri\src-tauri\windows\hooks.nsh"
$clave = 'Software\MetalDaze-prueba-gancho'
$t = Join-Path $env:TEMP ("md-gancho-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
$roaming = "$t\Roaming"; $local = "$t\Local"; $temp = "$t\Temp"
$programa = "$local\Programs\MetalDaze-Launcher"
$fallos = 0
function Ok($cond, $texto) { if ($cond) { "OK    $texto" } else { "FALLO $texto"; $script:fallos++ } }
function Poner($ruta) { New-Item -ItemType File -Force $ruta | Out-Null; Set-Content $ruta 'x' }
function Compilar($nsi, $exe) {
    & $makensis /V1 /INPUTCHARSET UTF8 $nsi | Out-Null
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $exe)) { throw "makensis falló con $nsi" }
}

try {
    # ── Instalación Electron falsa ──────────────────────────────────────────
    Poner "$programa\MetalDaze-Launcher.exe"
    Poner "$programa\resources\app.asar"
    # Desinstalador falso: borra el programa (como el real con RMDir /r $INSTDIR
    # salvo a sí mismo) y anota con qué argumentos lo llamaron.
    $nsiDes = "$t\desinstalador.nsi"
    @"
Unicode true
SilentInstall silent
RequestExecutionLevel user
OutFile "$programa\Uninstall MetalDaze-Launcher.exe"
Section
  Delete "`$EXEDIR\MetalDaze-Launcher.exe"
  RMDir /r "`$EXEDIR\resources"
  FileOpen `$0 "$t\desinstalado.txt" w
  FileWrite `$0 `$CMDLINE
  FileClose `$0
SectionEnd
"@ | Set-Content $nsiDes -Encoding UTF8
    Compilar $nsiDes "$programa\Uninstall MetalDaze-Launcher.exe"

    $datos = "$roaming\MetalDaze-Launcher"
    Set-Content "$datos\launcher-data.json" '{"cuentas":1}' -Force -ErrorAction SilentlyContinue
    Poner "$datos\launcher-data.json"; Poner "$datos\key.txt"
    foreach ($c in 'Cache\f_000001', 'Code Cache\js\index', 'GPUCache\data_0', 'Local Storage\leveldb\LOG', 'Network\Cookies', 'DawnWebGPUCache\index') { Poner "$datos\$c" }
    foreach ($f in 'Local State', 'Preferences', 'DIPS', '.updaterId', 'puente.json') { Poner "$datos\$f" }
    $juego = "$roaming\.MetalDaze"
    foreach ($c in 'loader\forge\x.jar', 'runtime\jre-17\bin\java.exe', 'instances\Velgrave\mods\a.jar', 'instances\Velgrave\options.txt', 'versions\1.20.1\1.20.1.json', 'jvm\java-runtime-gamma\x', 'libraries\x.jar', 'assets\indexes\5.json') { Poner "$juego\$c" }
    Poner "$local\metaldaze-launcher-updater\pending\MetalDaze-Launcher-win.exe"
    Poner "$temp\metaldaze-puente\MetalDaze-Launcher-3.0.0-setup.exe"
    Poner "$local\com.metaldaze.launcher\EBWebView\x"

    New-Item -Path "HKCU:\$clave" -Force | Out-Null
    Set-ItemProperty -Path "HKCU:\$clave" -Name InstallLocation -Value $programa

    # ── Instalador mínimo con el gancho ─────────────────────────────────────
    $nsi = "$t\prueba.nsi"
    $exe = "$t\prueba.exe"
    @"
Unicode true
SilentInstall silent
RequestExecutionLevel user
OutFile "$exe"
!include LogicLib.nsh
!define MD_CLAVE_ELECTRON "$clave"
!define MD_APPDATA "$roaming"
!define MD_LOCALAPPDATA "$local"
!define MD_TEMP "$temp"
!include "$gancho"
Section
  !insertmacro NSIS_HOOK_POSTINSTALL
SectionEnd
"@ | Set-Content $nsi -Encoding UTF8
    Compilar $nsi $exe

    $p = Start-Process $exe -Wait -PassThru
    Ok ($p.ExitCode -eq 0) 'el gancho termina sin error'

    $args = if (Test-Path "$t\desinstalado.txt") { Get-Content "$t\desinstalado.txt" -Raw } else { '' }
    Ok ($args -match '/currentuser' -and $args -match '/S' -and $args -match [regex]::Escape("_?=$programa")) "desinstalador llamado con /currentuser /S _?= ($($args.Trim()))"
    Ok (-not (Test-Path $programa)) 'carpeta del programa Electron borrada (incluido el desinstalador)'
    Ok (-not (Test-Path "$local\metaldaze-launcher-updater")) 'caché de electron-updater borrada'
    Ok (-not (Test-Path "$temp\metaldaze-puente")) 'instalador descargado por el puente borrado'
    foreach ($c in 'Cache', 'Code Cache', 'GPUCache', 'Local Storage', 'Network', 'DawnWebGPUCache', 'Local State', 'Preferences', 'DIPS', '.updaterId', 'puente.json') {
        Ok (-not (Test-Path "$datos\$c")) "datos de Electron: '$c' borrado"
    }
    Ok (-not (Test-Path "$juego\loader")) 'juego: loader/ borrado'
    Ok (-not (Test-Path "$juego\runtime")) 'juego: runtime/ borrado'
    Ok ((Test-Path "$datos\launcher-data.json") -and (Test-Path "$datos\key.txt")) 'CONSERVA launcher-data.json y key.txt'
    Ok ((Test-Path "$juego\instances\Velgrave\mods\a.jar") -and (Test-Path "$juego\instances\Velgrave\options.txt")) 'CONSERVA las instancias'
    Ok ((Test-Path "$juego\versions") -and (Test-Path "$juego\jvm") -and (Test-Path "$juego\libraries") -and (Test-Path "$juego\assets")) 'CONSERVA versions, jvm, libraries y assets'
    Ok (Test-Path "$local\com.metaldaze.launcher\EBWebView\x") 'CONSERVA los datos del launcher nuevo'

    # ── Sin launcher Electron (actualización Tauri -> Tauri): no borra nada ─
    Remove-Item "HKCU:\$clave" -Recurse -Force
    Poner "$local\metaldaze-launcher-updater\pending\x.exe"; Poner "$juego\loader\x"; Poner "$datos\Preferences"
    $p = Start-Process $exe -Wait -PassThru
    Ok (($p.ExitCode -eq 0) -and (Test-Path "$local\metaldaze-launcher-updater\pending\x.exe") -and (Test-Path "$juego\loader\x") -and (Test-Path "$datos\Preferences")) 'sin launcher Electron no borra nada'
}
finally {
    Remove-Item "HKCU:\$clave" -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item $t -Recurse -Force -ErrorAction SilentlyContinue
}
if ($fallos) { "`n$fallos fallo(s)"; exit 1 } else { "`nTodo bien" }
