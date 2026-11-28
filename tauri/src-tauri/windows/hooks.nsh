; Ganchos del instalador NSIS de Tauri (bundle.windows.nsis.installerHooks).
;
; Tras instalar el launcher Tauri, si encuentra el launcher Electron antiguo:
;   1. lo desinstala;
;   2. borra lo que Electron deja y el launcher nuevo no usa: la caché de
;      electron-updater (guarda el instalador descargado, ~220 MB), las cachés
;      de Chromium de la carpeta de datos, el instalador que bajó la versión
;      puente, y las carpetas loader/ y runtime/ del juego (Forge y Java de
;      minecraft-java-core; el launcher nuevo usa versions/libraries/jvm).
; Así no quedan dos launchers ni restos, venga el jugador de la versión
; puente o de instalar a mano el instalador nuevo.
;
; NUNCA se borran launcher-data.json ni key.txt (cuentas y ajustes, que el
; launcher nuevo lee tal cual) ni las instancias.
;
; - La clave la escribe el instalador de electron-builder; su nombre es el uuid
;   v5 del appId (com.electron.metaldaze-launcher), igual en todas las
;   instalaciones.
; - "_?=" hace que el desinstalador corra en su sitio y que ExecWait espere a
;   que termine (sin eso se copia a %TEMP% y ExecWait vuelve al instante). Por
;   eso después se borra a mano el propio desinstalador y la carpeta vacía.
; - El desinstalador de electron-builder no borra los datos del jugador
;   (%APPDATA%\MetalDaze-Launcher) salvo con --delete-app-data, que no se pasa.
; - Si no hay launcher Electron (instalación nueva o actualización Tauri ->
;   Tauri) no hace nada.
;
; Las rutas son !define para poder probar el gancho con carpetas y una clave
; de registro falsas (tools/puente/prueba-gancho.ps1).

!ifndef MD_CLAVE_ELECTRON
  !define MD_CLAVE_ELECTRON "Software\eab8fe89-e243-5409-aa49-56c4b58c4cf4"
!endif
!ifndef MD_APPDATA
  !define MD_APPDATA "$APPDATA"
!endif
!ifndef MD_LOCALAPPDATA
  !define MD_LOCALAPPDATA "$LOCALAPPDATA"
!endif
!ifndef MD_TEMP
  !define MD_TEMP "$TEMP"
!endif

!define MD_DATOS_ELECTRON "${MD_APPDATA}\MetalDaze-Launcher"

!macro MD_BORRAR_CARPETA RUTA
  RMDir /r "${RUTA}"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  Push $0
  ReadRegStr $0 HKCU "${MD_CLAVE_ELECTRON}" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\Uninstall MetalDaze-Launcher.exe"
    DetailPrint "Quitando el launcher anterior: $0"
    ExecWait '"$0\Uninstall MetalDaze-Launcher.exe" /currentuser /S _?=$0'
    Delete "$0\Uninstall MetalDaze-Launcher.exe"
    RMDir "$0"

    DetailPrint "Borrando archivos del launcher anterior"
    ; Caché de electron-updater (updaterCacheDirName de app-update.yml).
    !insertmacro MD_BORRAR_CARPETA "${MD_LOCALAPPDATA}\metaldaze-launcher-updater"
    ; Instalador que descargó la versión puente (src/puente.js).
    !insertmacro MD_BORRAR_CARPETA "${MD_TEMP}\metaldaze-puente"
    ; Carpetas y archivos de Chromium/Electron en la carpeta de datos.
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\blob_storage"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\Cache"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\Code Cache"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\Crashpad"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\DawnCache"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\DawnGraphiteCache"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\DawnWebGPUCache"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\GPUCache"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\IndexedDB"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\Local Storage"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\Network"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\Service Worker"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\Session Storage"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\Shared Dictionary"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\shared_proto_db"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\VideoDecodeStats"
    !insertmacro MD_BORRAR_CARPETA "${MD_DATOS_ELECTRON}\WebStorage"
    Delete "${MD_DATOS_ELECTRON}\.updaterId"
    Delete "${MD_DATOS_ELECTRON}\Cookies"
    Delete "${MD_DATOS_ELECTRON}\Cookies-journal"
    Delete "${MD_DATOS_ELECTRON}\DIPS"
    Delete "${MD_DATOS_ELECTRON}\DIPS-journal"
    Delete "${MD_DATOS_ELECTRON}\DIPS-wal"
    Delete "${MD_DATOS_ELECTRON}\Local State"
    Delete "${MD_DATOS_ELECTRON}\Network Persistent State"
    Delete "${MD_DATOS_ELECTRON}\Preferences"
    Delete "${MD_DATOS_ELECTRON}\SharedStorage"
    Delete "${MD_DATOS_ELECTRON}\SharedStorage-wal"
    Delete "${MD_DATOS_ELECTRON}\TransportSecurity"
    Delete "${MD_DATOS_ELECTRON}\Trust Tokens"
    Delete "${MD_DATOS_ELECTRON}\Trust Tokens-journal"
    Delete "${MD_DATOS_ELECTRON}\puente.json"
    ; Juego: carpetas de minecraft-java-core que el launcher nuevo no usa.
    !insertmacro MD_BORRAR_CARPETA "${MD_APPDATA}\.MetalDaze\loader"
    !insertmacro MD_BORRAR_CARPETA "${MD_APPDATA}\.MetalDaze\runtime"
  ${EndIf}
  Pop $0
!macroend
