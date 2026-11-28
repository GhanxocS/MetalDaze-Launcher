# Publicar una versión (Electron → puente → Tauri)

## Cómo pasan los jugadores de Electron a Tauri

1. El launcher Electron instalado (2.0.0 o anterior) usa `electron-updater`: lee
   `latest.yml` de la **última versión** de GitHub y, si trae una versión mayor,
   la descarga y la instala encima.
2. Esa versión es la **puente, 2.9.0**: el mismo launcher Electron con
   `src/puente.js`. Al arrancar lee `latest.json` de la última versión de GitHub
   (el archivo del actualizador de Tauri). Si hay una versión 3.x:
   - si el launcher Tauri ya está instalado, lo abre y se cierra;
   - si no, descarga el instalador, **comprueba la firma** con la clave pública
     del actualizador, lo ejecuta en modo pasivo (`/P /R`) y se cierra.
   Si algo falla, sigue funcionando como Electron. Si el jugador cancela el
   instalador, espera 10 minutos antes de volver a intentarlo.
3. El instalador de Tauri, al terminar, **desinstala el launcher Electron**
   (`tauri/src-tauri/windows/hooks.nsh`), borra sus restos y abre el launcher
   nuevo. Restos que borra: caché de `electron-updater`
   (`%LOCALAPPDATA%\metaldaze-launcher-updater`, ~220 MB), cachés de Chromium de
   `%APPDATA%\MetalDaze-Launcher`, el instalador que bajó el puente
   (`%TEMP%\metaldaze-puente`) y `loader/` y `runtime/` de `%APPDATA%\.MetalDaze`.
   **Nunca** borra `launcher-data.json`, `key.txt` (cuentas cifradas) ni las
   instancias: Tauri los lee tal cual. Si no hay launcher Electron, no hace
   nada. Prueba con datos falsos: `powershell -File tools/puente/prueba-gancho.ps1`.

`electron-updater` busca `latest.yml` y sus instaladores **dentro de la última
versión** de GitHub (no acepta direcciones a otra versión). Por eso:

> **Cada versión Tauri que se publique tiene que llevar también `latest.yml` y
> los instaladores de la versión puente**, mientras quede algún jugador con
> Electron. Si una versión los olvida, esos jugadores dejan de ver
> actualizaciones (el launcher solo registra un error y sigue).

## Archivos de cada versión de GitHub (desde la 3.0.0)

| Archivo | Para quién | Sale de |
|---|---|---|
| `MetalDaze.Launcher_X.Y.Z_x64-setup.exe` | Instalación nueva y actualizador de Tauri | `tools/publicar/preparar-version.ps1` |
| `latest.json` | Actualizador de Tauri y versión puente | ídem |
| `MetalDaze-Launcher-win.exe`, `-win-x64.exe`, `-win-arm64.exe` | Jugadores con Electron | `npm run build` (raíz), carpeta `dist/` |
| `latest.yml` | `electron-updater` de los jugadores con Electron | ídem |

La versión puente se compila una vez (2.9.0) y sus cuatro archivos se suben
sin cambios a cada versión nueva.

## Pasos para la 3.0.0

1. Desplegar el backend (registro de jugadores en la rama `players-data`).
2. Compilar Tauri firmado: `powershell -File tools/publicar/preparar-version.ps1 -Notas "..."`.
3. Compilar la versión puente: en la raíz, `npm run build` (sale en `dist/`).
   La versión (2.9.0) está en el `package.json` de la raíz. No cambiar `name`
   ni la configuración de `build.js`: el appId, la carpeta de instalación y la
   carpeta de datos salen de ahí y deben seguir iguales que en la 2.0.0.
4. **Probar en un equipo o máquina virtual limpia** (nunca en el equipo con los
   datos de juego reales): instalar la 2.0.0 de GitHub, iniciar sesión,
   publicar las versiones en un repositorio de pruebas o con un borrador, y
   comprobar 2.0.0 → 2.9.0 → 3.0.0 con la cuenta conservada.
5. Crear en GitHub la versión `v3.0.0` (no borrador ni prelanzamiento) con los
   seis archivos de la tabla.
6. Después, comprobar con un launcher 2.0.0 real que actualiza.

## Ojo

- La versión de Tauri debe ser siempre **≥ 3.0.0** y mayor que la anterior.
- La clave privada del actualizador (`%USERPROFILE%\.tauri\metaldaze-launcher-v2.key`)
  firma todo: la usa el actualizador de Tauri y también la versión puente
  (lleva la clave pública copiada en `src/puente.js`). Si se pierde, no hay
  forma de actualizar.
- En Windows 10 sobre ARM la versión puente no migra (no puede ejecutar
  programas x64) y el jugador sigue con Electron.
- Prueba sin instalar nada: `npx electron tools/puente/prueba-puente.js`
  (necesita el instalador firmado en `tools/publicar/salida/`); con `--app`
  prueba el código ofuscado que genera `npm run build`. El BLAKE2b propio
  (`src/blake2b.js`, Electron no lo trae) se compara con el de Node con
  `node tools/puente/prueba-blake2b.js`.
- Si `npm run build` falla con "Cannot create symbolic link" al descomprimir
  `winCodeSign`, descomprimirlo a mano en
  `%LOCALAPPDATA%\electron-builder\Cache\winCodeSign\winCodeSign-2.6.0` con el
  `7za.exe` de `node_modules\7zip-bin` (los dos errores son de archivos de
  macOS y no importan).
