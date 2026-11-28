; Ganchos del instalador NSIS de Tauri (bundle.windows.nsis.installerHooks).
;
; Tras instalar el launcher Tauri se desinstala el launcher Electron antiguo,
; si está. Así no quedan dos launchers ni dos accesos directos, venga el
; jugador de la versión puente o de instalar a mano el instalador nuevo.
;
; - La clave la escribe el instalador de electron-builder; su nombre es el uuid
;   que deriva del appId, igual en todas las instalaciones (comprobado en una
;   instalación real de la 2.0.0).
; - "_?=" hace que el desinstalador corra en su sitio y que ExecWait espere a
;   que termine (sin eso se copia a %TEMP% y ExecWait vuelve al instante). Por
;   eso después se borra a mano el propio desinstalador y la carpeta vacía.
; - El desinstalador de electron-builder no borra los datos del jugador
;   (%APPDATA%\MetalDaze-Launcher) salvo con --delete-app-data, que no se pasa.
; - RMDir sin /r: solo borra la carpeta si quedó vacía.
; - En las actualizaciones Tauri -> Tauri la clave ya no existe y no hace nada.
!macro NSIS_HOOK_POSTINSTALL
  Push $0
  ReadRegStr $0 HKCU "Software\eab8fe89-e243-5409-aa49-56c4b58c4cf4" "InstallLocation"
  ${If} $0 != ""
  ${AndIf} ${FileExists} "$0\Uninstall MetalDaze-Launcher.exe"
    DetailPrint "Quitando el launcher anterior: $0"
    ExecWait '"$0\Uninstall MetalDaze-Launcher.exe" /currentuser /S _?=$0'
    Delete "$0\Uninstall MetalDaze-Launcher.exe"
    RMDir "$0"
  ${EndIf}
  Pop $0
!macroend
