# Contrato `window.api` (UI ↔ Rust)

Único puente entre la interfaz y el sistema en la versión Tauri. La UI **no** tiene
`require`, ni `fs`, ni `shell`: solo puede llamar a las funciones de esta tabla.

- Implementación JS: `tauri/ui/assets/js/api.js` (sobre `invoke`/`listen` de `@tauri-apps/api`).
- Implementación Rust: `tauri/src-tauri/src/commands/`.
- Permisos: `tauri/src-tauri/capabilities/` (cada ventana solo recibe los comandos que usa).

## Reglas del contrato

1. Todas las funciones son **asíncronas** (devuelven `Promise`), salvo `api.pkg` y
   `api.system.platform`, que son constantes.
2. Un comando aún no portado **rechaza** con `{ code: 'NOT_IMPLEMENTED', message }`.
   Nunca devuelve datos falsos.
3. Los demás errores rechazan con `{ code, message }` (`INVALID_ARGUMENT`, `IO`, `NETWORK`, `WINDOW`).
   Excepción: las funciones que reemplazan a un `ipcRenderer.send` ("dispara y olvida": todo `api.window`,
   `api.discord`, `api.shell.openExternal`, `api.game.kill`, `api.updater.start`, `api.instances.openRoot` y
   `openFolder`) **nunca rechazan**, igual que el original; el fallo solo queda registrado en la consola.
4. Ningún comando acepta rutas de archivo ni comandos arbitrarios desde la UI. Los archivos
   se identifican por **nombre de instancia** (validado en Rust: sin `/`, `\`, `..` ni `:`),
   y la ruta real la arma Rust.
5. Las URLs que llegan de la UI se validan en Rust (solo `https://`, o `http://` para
   enlaces externos) antes de usarse.

Estado: **✅** portado en la Fase 1 · **⏳** stub `NOT_IMPLEMENTED` (fase indicada).

## 1. Ventana — `api.window`

Actúan sobre la ventana que llama (principal o de actualización).

| Función | Comando Rust | Reemplaza (Electron) | Estado |
|---|---|---|---|
| `minimize()` | `window_minimize` | `main-window-minimize` | ✅ |
| `toggleMaximize()` | `window_toggle_maximize` | `main-window-maximize` | ✅ |
| `close()` | `window_close` | `main-window-close` (cierra la app) y `update-window-close` (cierra solo esa ventana) | ✅ |
| `hide()` / `show()` | `window_hide` / `window_show` | `main-window-hide` / `-show` | ✅ |
| `setLoginSize()` | `window_set_login_size` | `main-window-login-size` (480×650, mínimo igual, centrada) | ✅ |
| `setHomeSize()` | `window_set_home_size` | `main-window-home-size` (1280×720, mínimo igual, centrada) | ✅ |
| `setProgress(progress, size)` | `window_set_progress` | `main-window-progress`, `update-window-progress` | ✅ |
| `setProgressIndeterminate()` | `window_set_progress_indeterminate` | `*-progress-load` (`setProgressBar(2)`) | ✅ |
| `resetProgress()` | `window_reset_progress` | `*-progress-reset` | ✅ |
| `openDevTools()` | `window_open_devtools` | `main-window-dev-tools(-close)`, `update-window-dev-tools`. Solo en builds de desarrollo; en producción no hace nada | ✅ |
| `openMain()` | `window_open_main` | `main-window-open` (la llama la ventana de actualización) | ✅ |
| `onMaximizedChange(cb)` → `unlisten` | evento `window-maximized-change` (`boolean`) | evento homónimo | ✅ |

`main-window-reload` existía en `app.js` pero ningún archivo de la UI lo usa: no se porta.

## 2. Tema, rutas y sistema

| Función | Comando Rust | Reemplaza | Estado |
|---|---|---|---|
| `api.theme.isDark(theme)` → `boolean` | `theme_is_dark` | `is-dark-theme` (`'dark'`/`'light'`/otro = tema del sistema) | ✅ |
| `api.paths.userData()` → `string` | `path_user_data` | `path-user-data` | ✅ |
| `api.paths.appData()` → `string` | `path_app_data` | `appData` | ✅ |
| `api.paths.instances()` → `string` | `path_instances` | `storage-get-instances-path` (`%APPDATA%\.MetalDaze`) | ✅ |
| `api.system.platform` (`'win32'`/`'darwin'`/`'linux'`) | constante que Rust inyecta al crear la ventana (no es un comando) | `process.platform`, `os.platform()` | ✅ |
| `api.system.memory()` → `{ total, free }` (bytes) | `system_memory` | `os.totalmem()`, `os.freemem()` | ✅ |
| `api.pkg` → `{ name, version, url, repository }` | constante de compilación (Vite) | `require('../package.json')` | ✅ |
| `api.backgrounds` → `{ dark: [], light: [], easterEgg: [] }` | constante de compilación (Vite) | `fs.existsSync`/`fs.readdirSync` de `assets/images/background/*` | ✅ |

## 3. Base de datos local — `api.db`

Reemplaza `electron-store` + `crypto` + `fs` + `path` de `utils/database.js`. Mismo esquema:
archivo `launcher-data.json`, una clave por tabla, cada tabla es un arreglo de objetos con campo `ID`.
Tablas en uso: `configClient`, `accounts`, `skinHistory`, `claimedInstances`, `modpackVersion`, `playtime`
(y las que use `skins.js`). El nombre de tabla se valida en Rust (`[A-Za-z0-9_]+`).

| Función | Comando Rust | Estado |
|---|---|---|
| `create(table, data)` → objeto con `ID` nuevo (máximo + 1) | `db_create` | ✅ |
| `read(table, key = 1)` → objeto o `undefined` | `db_read` | ✅ |
| `readAll(table)` → arreglo | `db_read_all` | ✅ |
| `update(table, data, key = 1)` (crea la fila si no existe) | `db_update` | ✅ |
| `delete(table, key = 1)` | `db_delete` | ✅ |

**Cifrado:** en producción el archivo va cifrado con la clave de `key.txt`, en el mismo formato que
`electron-store` 8.2.0 / `conf` 10.2.0 (detalle en `tauri/src-tauri/src/store_crypto.rs`), así que es el mismo
archivo que usa el launcher Electron. En desarrollo va en texto plano, igual que con `NODE_ENV=dev`.
Un archivo que no se puede leer es un error: nunca se trata como base vacía. `ID` puede ser número
(cuentas) o texto (nombre de instancia).

## 4. Backend — `api.backend`

Reemplaza `node-fetch` y `xml-js` de `utils/config.js`. La URL base sale de `package.json` (`url`)
y queda fija en Rust; la UI no la elige.

| Función | Comando Rust | Reemplaza | Estado |
|---|---|---|---|
| `getConfig()` | `backend_get_config` | `GET /config` | ✅ |
| `getInstances(uuid?)` → arreglo | `backend_get_instances` | `GET /instances` con `x-account-uuid` y `x-dev-token`. **El dev-token lo lee Rust** de `<userData>/dev-token.txt`; la UI nunca lo ve | ✅ |
| `getTags()` → arreglo (`[]` si falla) | `backend_get_tags` | `GET /tags` | ✅ |
| `getNews()` → arreglo | `backend_get_news` | `GET /articles`, o el RSS de `config.rss` (lo resuelve Rust) | ✅ |
| `registerPlayer(uuid, name)` | `backend_register_player` | `POST /players/register` (`home.js`) | ✅ |

## 5. Cuentas — `api.auth`

Reemplaza `Microsoft`, `Mojang` y `AZauth` de `minecraft-java-core`. La UI recibe el objeto de cuenta y lo guarda con `api.db`,
como antes, pero **sin tokens**: `access_token`, `refresh_token` y `client_token` nunca llegan a la UI. Rust los retiene al
iniciar sesión o refrescar, los añade al guardar la cuenta y los lee él mismo para lanzar el juego. Lo que la UI escriba en
esos campos se ignora. En disco la cuenta conserva la misma forma que en la versión Electron.

`microsoftRefresh` devuelve la cuenta o `{ error, errorType }`. Solo `errorType: 'oauth2'` significa que Microsoft rechazó la
sesión (la UI borra la cuenta); con `network` u otro valor la cuenta se conserva.

AZauth y las cuentas Mojang en línea quedan fuera por decisión del proyecto (2026-11-13): sus comandos responden `NOT_IMPLEMENTED`.

| Función | Comando Rust | Reemplaza | Estado |
|---|---|---|---|
| `microsoftLogin()` → cuenta o `'cancel'` | `auth_microsoft_login` | `Microsoft-window` (`new Microsoft(client_id).getAuth()`). El `client_id` lo toma Rust de `/config` | ✅ |
| `microsoftRefresh(account)` | `auth_microsoft_refresh` | `new Microsoft(client_id).refresh(account)` | ✅ |
| `offlineLogin(name)` | `auth_offline_login` | `Mojang.login(name)` sin contraseña: cuenta local con identificador aleatorio, sin red | ✅ |
| `mojangRefresh(account)` | `auth_mojang_refresh` | `Mojang.refresh(account)` | ⏳ fuera de alcance |
| `azauthLogin(email, password, a2f?)` | `auth_azauth_login` | `new AZauth(url).login(...)` | ⏳ fuera de alcance |
| `azauthVerify(account)` | `auth_azauth_verify` | `new AZauth(url).verify(account)` | ⏳ fuera de alcance |

## 6. Juego — `api.game`

Reemplaza `Launch` de `minecraft-java-core` y el parche a `child_process.spawn` de `home.js`
(el proceso de Java pasa a ser propiedad de Rust).

| Función | Comando Rust | Reemplaza | Estado |
|---|---|---|---|
| `launch({ instance, skipVerify, verifyOnly })` | `game_launch` | `new Launch().Launch(opt)`. Solo recibe el nombre de la instancia y dos banderas; Rust arma URL, rutas, Java, memoria y argumentos a partir de `/instances` y de `configClient` (referencia: `startGame` en `src/assets/js/panels/home.js`). El modo seguro lo sigue aplicando la UI con `api.instances.*Options` | ✅ |
| `kill()` | `game_kill` | `taskkill /PID … /F /T` sobre el proceso que Rust mismo lanzó (ya no hace falta buscarlo por línea de comando) | ✅ |
| `on(evento, cb)` → `unlisten` | eventos `game://<evento>` | `launch.on(...)`. Cada evento lleva **un** dato: `progress` y `check` → `{ progress, size }`; `extract` y `patch` → texto; `estimated` → segundos; `speed` → bytes/s; `data` → una línea de la salida del juego (la primera marca que el juego arrancó); `close` → código de salida; `cancelled` → sin dato (el jugador canceló antes de que el juego arrancara); `error` → `{ error \| message }` | ✅ |

## 7. Instancias en disco — `api.instances`

Reemplaza los usos de `fs`/`path` sobre `%APPDATA%\.MetalDaze\instances\<nombre>\` y los de
`storage-open-folder`.

| Función | Comando Rust | Reemplaza | Estado |
|---|---|---|---|
| `list()` → nombres de carpeta | `instances_list` | `fs.readdirSync(INSTANCES_DIR)` (`settings.js`) | ✅ |
| `readOptions(name)` → texto o `null` | `instances_read_options` | `fs.readFileSync(options.txt)` (`home.js`, `settings.js`) | ✅ |
| `writeOptions(name, text)` | `instances_write_options` | `fs.writeFileSync(options.txt)` (crea la carpeta si falta) | ✅ |
| `deleteOptions(name)` | `instances_delete_options` | `fs.rmSync(options.txt)` (restaurar modo seguro) | ✅ |
| `openRoot()` | `instances_open_root` | `storage-open-folder` con la raíz (`settings.js`) | ✅ |
| `openFolder(name)` | `instances_open_folder` | `storage-open-folder` con la carpeta de la instancia | ✅ |
| `openLatestCrashReport(name)` → `boolean` (hay o no reportes) | `instances_open_latest_crash_report` | `fs.readdirSync(crash-reports)` + `storage-open-folder` | ✅ |
| `storageInfo()` → `{ instancesSize, diskFree, diskTotal }` | `instances_storage_info` | `storage-get-info` | ✅ |
| `manifestHash(name)` → SHA-1 o `null` | `instances_manifest_hash` | `nodeFetch(instance.url)` + `crypto.createHash('sha1')` | ✅ |
| `screenshots()` → `[{ instance, fileName, mtime, url }]` | `instances_screenshots` | `fs.readdirSync(screenshots)` + `file:///` (`media.js`). `url` usa el protocolo `asset:` (`http://asset.localhost/…`), con alcance limitado a `instances/*/screenshots/*` | ✅ |

## 8. Otros

| Función | Comando Rust | Reemplaza | Estado |
|---|---|---|---|
| `api.shell.openExternal(url)` | `shell_open_external` | `shell.openExternal` (redes sociales, página de actualización). Solo `http(s)://` | ✅ |
| `api.dialog.pickJavaExecutable()` → ruta o `null` | `dialog_pick_java` | `<input type="file">` + `File.path` (propiedad exclusiva de Electron) | ✅ |
| `api.server.status(ip, port)` → `{ error?, ms, playersConnect }` | `server_status` | `new Status(ip, port).getStatus()`. Hoy es código muerto: `setStatus` sale sin hacer nada porque los elementos de estado del servidor ya no están en el HTML | ⏳ sin prioridad |
| `api.skins.fetchTexture(url)` → `data:image/png;base64,…` | `skins_fetch_texture` | `nodeFetch(url)` + `buffer.toString('base64')` (`skin2D.js`) | ✅ |
| `api.discord.init()` / `destroy()` | `discord_init` / `discord_destroy` | `discord-rpc-init` / `-destroy` | ✅ |
| `api.updater.check()` | `updater_check` | `update-app` (`autoUpdater.checkForUpdates()`) | ✅ (sin probar con una versión publicada) |
| `api.updater.start()` | `updater_start` | `start-update` | ✅ (sin probar con una versión publicada) |
| `api.updater.on(evento, cb)` → `unlisten` | eventos `updater://<evento>` | mismos nombres que en Electron: `updateAvailable`, `update-not-available`, `download-progress` (`{ transferred, total }`), `error` | ✅ (sin probar con una versión publicada) |
| `api.updater.latestRelease()` → `{ tag_name, html_url, assets }` | `updater_latest_release` | `nodeFetch('https://api.github.com/repos/GhanxocS/MetalDaze-Launcher/releases/latest')` (`home.js`) y la búsqueda de instalador para macOS/Linux (`index.js`) | ✅ |

## 9. Inventario: módulos de Node por archivo → función del contrato

| Archivo de la UI | Usaba | Ahora |
|---|---|---|
| `index.js` | `electron` (ipcRenderer, shell), `package.json`, `os`, `node-fetch` | `api.window`, `api.theme`, `api.updater`, `api.shell`, `api.pkg`, `api.system.platform` |
| `launcher.js` | `minecraft-java-core` (AZauth, Microsoft, Mojang), `electron`, `fs`, `os` | `api.auth`, `api.window`, HTML de paneles importado en compilación (`?raw`), `api.system.platform` |
| `utils.js` | `electron`, `minecraft-java-core` (Status), `fs`, `package.json` | `api.theme`, `api.paths.appData`, `api.server.status`, `api.backgrounds`, `api.pkg` |
| `utils/config.js` | `package.json`, `node-fetch`, `xml-js`, `electron`, `fs`, `path` | `api.backend` |
| `utils/database.js` | `electron-store`, `crypto`, `path`, `fs`, `electron` | `api.db` |
| `utils/popup.js` | `electron` | `api.window.close` |
| `utils/Skin/skin2D.js` | `node-fetch` | `api.skins.fetchTexture` |
| `panels/home.js` | `minecraft-java-core` (Launch), `electron`, `fs`, `path`, `crypto`, `node-fetch`, `child_process` | `api.game`, `api.instances`, `api.backend.registerPlayer`, `api.shell`, `api.window`, `api.discord`, `api.updater.latestRelease` |
| `panels/login.js` | `minecraft-java-core` (AZauth, Mojang), `electron` | `api.auth`, `api.window.setHomeSize` |
| `panels/media.js` | `electron`, `fs`, `path` | `api.instances.screenshots` |
| `panels/settings.js` | `electron`, `os`, `path`, `fs` | `api.window`, `api.system.memory`, `api.instances`, `api.dialog`, `api.paths` |
| `panels/skins.js` | `skinview3d` (con `require`) | `import` ES normal, empaquetado por Vite |
| `utils/discordRPC.js`, `windows/*.js`, `app.js` | proceso principal de Electron | pasan a Rust (`tauri/src-tauri/src/`); no existen en la UI de Tauri |

Sin dependencias de Node (se copian tal cual): `panels/discover.js`, `utils/i18n.js`,
`utils/logger.js`, `utils/slider.js`, `utils/skin.js`, `utils/Skin/table.js`.
