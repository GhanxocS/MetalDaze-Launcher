# Línea base (Fase 1)

Estado de referencia del launcher Electron antes de la migración, y resultado del checklist
de regresión (sección 4 de `MIGRACION.md`) al cierre de la Fase 1. Fecha: 2026-11-10.

## Entorno

| Herramienta | Versión |
|---|---|
| Windows | 11 Pro 10.0.26300 |
| Node.js | 26.13.0 (npm 11.20.0) |
| Rust | 1.99.1, toolchain `stable-x86_64-pc-windows-msvc` |
| Visual Studio Build Tools | 2022 (17.14), componente C++ |
| WebView2 | 157.0.4341.42 |
| Tauri | 2.12 (CLI y API 2.12.4) |
| Vite | 8.3.7 |
| Electron (línea base) | 40.0.0, `minecraft-java-core` 4.2.5 |

Notas de instalación:
- npm 11 ya no ejecuta por defecto los scripts de instalación de los paquetes: tras `npm install`
  hay que correr `node node_modules/electron/install.js` para bajar el binario de Electron.
- Con Node 26 ese script termina sin error pero deja la extracción a medias. Solución usada:
  descomprimir a mano `electron-v40.0.0-win32-x64.zip` desde `%LOCALAPPDATA%\electron\Cache`
  en `node_modules/electron/dist` y crear `node_modules/electron/path.txt` con el texto `electron.exe`.
- `npm install` modifica `package-lock.json`; se restauró con `git checkout` para no alterar la versión Electron.

## Cómo se obtuvo

Se ejecutaron tres variantes, todas en **modo desarrollo** (datos en una carpeta `data/` local,
sin cifrado, sin tocar la instalación real) y con la misma base de datos de prueba: una única
cuenta offline ficticia (`PruebaMD`).

| Variante | Qué es | Cómo se lanzó |
|---|---|---|
| **Código fuente** | `src/` sin modificar | `electron .` con `NODE_ENV=dev` |
| **Build respaldada** | Copia de `MetalDazeLauncherV2\app\app` (JS ofuscado) montada en `test/build-respaldada/` (ignorada por git) con su `package.json` apuntando a `app/app.js`. La carpeta original no se tocó | igual |
| **Tauri** | `tauri/` | `tauri dev` y también la versión empaquetada (`tauri build --debug --no-bundle`) |

Cada vista se abrió por el puerto de depuración remota, se capturó a 1280×720 (480×650 el login)
y las capturas se compararon píxel a píxel. Las capturas están en `docs/baseline/electron/`
y `docs/baseline/tauri/`.
Las de Ajustes › Java y Ajustes › Almacenamiento se sacaron del repositorio porque mostraban
rutas locales del equipo de desarrollo (nombre de usuario de Windows y carpetas).

Las herramientas usadas están en `tools/capturas/`. Para repetirlo hay que tener en cuenta que una ventana de Electron tapada por otra deja de
dibujar y la captura se queda colgada: se ejecuta una app a la vez y con su ventana al frente.

## Resultado 1 — código fuente contra build respaldada

**Sin diferencias.** Inicio, Skins, Media y Acerca de coinciden al 100 %; en las demás vistas
ningún píxel difiere de forma visible salvo datos que cambian solos (RAM disponible, ruta de la
carpeta de datos y el uuid de la cuenta offline, que es aleatorio en cada arranque).

Alcance: esto cubre lo que se ve y el arranque (config, instancias, noticias, cuenta guardada).
**No** cubre lo que requiere una cuenta real o lanzar el juego; eso queda en la tabla de abajo.

## Resultado 2 — Electron contra Tauri

Píxeles con diferencia visible (más de 24/255 en algún canal):

| Vista | Diferencia | Causa |
|---|---|---|
| Login | 0 % (idéntica) | — |
| Inicio, Skins, Descubrir, Noticias, Media | 0 % | — |
| Ajustes › Apariencia, Integraciones, Juego, Acerca de | 0 % | — |
| Ajustes › Cuentas | 0,09 % | uuid aleatorio de la cuenta offline |
| Ajustes › Java | 1,2 % | RAM disponible y ruta de la carpeta de datos de desarrollo |
| Ajustes › Almacenamiento | 0,1 % | tamaño y espacio en disco muestran "Error": `instances_storage_info` aún es un stub (Fase 2) |

La versión empaquetada de Tauri coincide con `tauri dev` (0 % salvo RAM y uuid).

Se verificó además en la app Tauri en marcha:
- Maximizar y restaurar (con el evento que cambia el ícono), minimizar, ocultar y mostrar,
  tamaños de login (480×650) y de inicio (1280×720), barra de progreso de la barra de tareas.
- Flujo ventana de actualización → ventana principal (2,8 s) y cierre de la de actualización.
- Segunda instancia: se cierra sola y deja intacta la primera.
- Zonas de arrastre: la barra de título y la barra de navegación arrastran; sus botones no.
- Modo de documento: sigue en *quirks mode* (los HTML no tienen `<!DOCTYPE>`), igual que en Electron.

## Seguridad comprobada en Tauri

- `window.require` y `window.__TAURI__` no existen en la página; `window.api` está congelado.
- Permisos por ventana: la principal no puede invocar `updater_check` ni `window_open_main`
  (son de la ventana de actualización); `plugin:fs|read_text_file`, `plugin:shell|execute` y
  `plugin:window|close` responden "not allowed".
- CSP (versión empaquetada): bloquea `fetch` a otros servidores, `eval`, scripts en línea,
  scripts de otros dominios e iframes. Permite las fuentes de Google Fonts y las imágenes `https`
  de las instancias. Sin violaciones durante el uso normal.

Deuda conocida: la CSP permite estilos en línea (`style-src 'unsafe-inline'`) porque los HTML de
los paneles y parte del JS usan atributos `style=""`. Quitarlo exige cambiar la UI y queda fuera
de esta migración.

## Checklist de regresión (sección 4)

✅ comprobado · ⏳ no portado todavía (stub `NOT_IMPLEMENTED`) · 👤 falta probarlo a mano con una cuenta real

| Punto | Electron (fuente y build) | Tauri, Fase 1 |
|---|---|---|
| Arranca; ventana de actualización y luego la principal | 👤 la de actualización solo aparece en modo producción; en desarrollo abre directo la principal ✅ | ✅ ambas (la de actualización con `MD_SPLASH=1`). Falta mirar a ojo que las esquinas del splash sean transparentes |
| Login Microsoft | 👤 | ⏳ Fase 2 |
| Login offline | ✅ solo el refresco de una cuenta offline ya guardada. El formulario offline no se muestra: con `online: true` en `/config` el login solo conecta el botón de Microsoft (el botón "Cuenta Mojang" no tiene acción en `login.js`) | ✅ igual (`auth_offline_login`) |
| AZauth | no aplica hoy (`online: true`) | ⏳ Fase 3 |
| Cuenta guardada se reconoce al reiniciar | ✅ (offline) · 👤 Microsoft | ✅ (offline) · ⏳ Microsoft |
| Lista de instancias, noticias y etiquetas | ✅ | ✅ |
| Lanzar vanilla, Forge y modpack; entrar a un mundo | 👤 | ⏳ Fase 2/3 |
| Barra de progreso y consola del juego | 👤 | ⏳ (la barra de la barra de tareas ya funciona) |
| "Verificar archivos" y actualización de modpack | 👤 | ⏳ |
| Skins (visor 3D) y capas | ✅ la vista abre · 👤 con una skin real | ✅ la vista abre · 👤 con una skin real |
| Ajustes: RAM, idioma, tema | ✅ se muestran | ✅ se muestran |
| Ajustes: ruta de Java, almacenamiento, abrir carpeta | 👤 | ⏳ Fase 2 |
| Discord Rich Presence | 👤 | ⏳ Fase 2 |
| Controles de ventana y tamaños | ✅ tamaños de login e inicio · 👤 minimizar, maximizar y arrastrar | ✅ todos, salvo arrastrar con el ratón 👤 (las zonas y el permiso sí están comprobados) |
| Cerrar sin procesos huérfanos | 👤 (en las pruebas se cerró matando el proceso) | ✅ con el botón de cerrar: termina el launcher y sus 6 procesos de WebView2 |

## Hallazgos

1. **Carpeta de datos real:** existe `%APPDATA%\MetalDaze-Launcher` con `launcher-data.json` y
   `key.txt` (o sea, cifrado). Confirma el nombre que usa Electron para `userData`. No se leyó su contenido.
2. **Datos del respaldo:** `MetalDazeLauncherV2\data\Launcher` no tiene `key.txt`: es de modo desarrollo, sin cifrar.
3. **Cuentas offline:** `Mojang.login(nombre)` genera un uuid aleatorio y el launcher lo llama en
   cada arranque, así que el uuid de una cuenta offline cambia cada vez. Se conservó igual.
4. **Carrera al guardar `configClient`:** varias partes de la UI leen, modifican y reescriben
   `configClient` sin coordinarse. En el primer arranque con una cuenta ya guardada,
   `account_selected` puede quedar en `null` aunque se haya elegido la cuenta. Ocurre igual en Electron.
5. **`setve.png`:** `panels/home.css` lo referencia con una ruta que no existe
   (`../images/default/setve.png` desde `css/panels/`). Ya fallaba en Electron; no se tocó.
6. **Enlaces de "Acerca de":** usan `target="_blank"`, que Electron bloquea a propósito
   (`setWindowOpenHandler`). En Tauri se probó con un clic real: tampoco abre ventana ni navegador.
7. **Tamaño actual:** la instalación de Electron ocupa 403 MB (ejecutable de 204 MB). Sirve de
   referencia para la medición de la Fase 4. Dato preliminar: el ejecutable de Tauri en modo
   producción pesa 5,5 MB (con la interfaz dentro; sin instalador y con buena parte de las
   funciones aún sin portar, así que crecerá).

## Cierre de la Fase 3 (2026-11-14)

### Lanzamiento, probado hasta el menú principal

| Qué | Cómo | Resultado |
|---|---|---|
| NeoForge 1.21.1 (instancia real, 3 mods) | Botón JUGAR, cuenta Microsoft | ✅ |
| Velgrave Classic: Forge 1.20.1, 175 mods, 880 MB | Botón JUGAR, cuenta Microsoft | ✅ |
| Entrar a un servidor con la cuenta Microsoft | Probado por el usuario | ✅ |
| Vanilla 1.8.9, 1.12.2, 1.16.5 y 1.21.1 | Prueba `lanza_hasta_el_menu` | ✅ |
| Forge 1.12.2 (recomendada) | Prueba `lanza_hasta_el_menu` | ✅ |
| Fabric y Quilt 1.21.1 | Prueba `lanza_hasta_el_menu` | ✅ |
| "Verificar archivos" | Menú de tres puntos | ✅ 7 s, sin abrir el juego |
| Cancelar una descarga al 17 % | Botón Cancelar | ✅ 0,4 s, sin archivos a medias |
| "Forzar cierre" | Botón | ✅ sin procesos de Java huérfanos |
| Modo seguro | — | 👤 sin probar |

Repetir la prueba de versiones (abre Minecraft de verdad), desde `tauri/src-tauri`:
`MD_PRUEBA_ROOT=<carpeta> MD_PRUEBA_LOADER=none|fabric|quilt|forge|neoforge MD_PRUEBA_MC=<versión>` y
`cargo test lanza_hasta_el_menu -- --ignored --nocapture`.

### Cuentas

- Inicio de sesión con Microsoft y refresco con token vigente y caducado: ✅ (probados por el usuario y en esta sesión).
- La interfaz no recibe tokens: al leer `accounts` solo ve perfil, nombre, uuid y tipo; el archivo en disco los conserva.
- La cuenta solo se borra si Microsoft rechaza la sesión. **Sin probar en vivo:** el caso de fallo de red durante el
  refresco (no se pudo provocar); está cubierto por la lógica y por pruebas unitarias de la forma de los errores.

### Pantallas

Las doce vistas se volvieron a capturar y comparar con las de Electron: 0 % de diferencia visible salvo los mismos
datos de antes (uuid, RAM, ruta) y Almacenamiento, que ahora muestra tamaños reales en lugar de "Error".

## Mediciones (Fase 4)

Mismo equipo, mismos datos de prueba, tres rondas alternadas. Electron en modo desarrollo desde el código fuente;
Tauri con la build de depuración empaquetada (la de producción leería los datos reales del jugador).

| | Electron | Tauri |
|---|---|---|
| Instalador de Windows x64 | 109,1 MB | **4,1 MB** |
| Ejecutable | 204 MB | **9,2 MB** |
| Instalación en disco | 403 MB | unos 10 MB (usa el WebView2 de Windows) |
| Arranque hasta pantalla útil | 3,6–3,9 s (21 s la primera vez, en frío) | 3,1–3,8 s |
| Memoria privada en reposo | 301–337 MB | 286–300 MB |

El tamaño baja unas 26 veces. El arranque y la memoria quedan prácticamente iguales, como preveía el plan: la interfaz
sigue corriendo sobre Chromium (WebView2) y el tiempo de arranque lo domina la respuesta del backend.

## Revisión de seguridad (Fase 4)

| Punto | Estado |
|---|---|
| Sin Node en la interfaz (`nodeIntegration`) | ✅ era el problema central; ya no existe |
| Permisos mínimos por ventana | ✅ solo comandos propios, escucha de eventos y arrastre; la ventana de Microsoft no tiene ninguno |
| CSP | ✅ sin scripts ni estilos en línea, sin `eval`, sin conexiones a otros servidores (2026-11-28: quitado `style-src 'unsafe-inline'`; los 12 `style=""` pasaron a CSS o a `elemento.style`; capturas iguales y sin violaciones). Deuda: `img-src https:` |
| Comandos sin rutas arbitrarias | ✅ los archivos se identifican por nombre de instancia validado |
| URLs que llegan de la UI | ✅ `shell_open_external` y `skins_fetch_texture` solo aceptan http(s); la segunda rechaza la red local y exige PNG |
| Manifiesto del modpack | ✅ rutas fuera de la instancia detienen el lanzamiento; manifiesto vacío no borra nada |
| Tokens fuera del alcance de la UI | ✅ |
| Ruta de Java configurable | ✅ debe ser absoluta y llamarse `java` o `javaw` |
| Base de datos | ✅ mismo cifrado que Electron; un archivo ilegible nunca se trata como vacío |
| Navegación y ventanas nuevas | ✅ bloqueadas fuera de la propia app |
| Herramientas de desarrollo | ✅ solo en builds de depuración |

Límites conocidos, aceptados por ahora:
- La clave de cifrado (`key.txt`) vive junto al archivo cifrado, igual que en Electron: protege de una lectura casual,
  no de alguien con acceso a la carpeta. Mover los tokens al almacén de credenciales de Windows rompería la vuelta a
  la versión Electron; se deja para después de publicar.
- ~~`skins_fetch_texture` valida el nombre del host, no la dirección a la que resuelve.~~ Resuelto (2026-11-28): solo acepta `textures.minecraft.net`.
- Descargas del modpack (2026-11-28): hasta 6 intentos por archivo con esperas de 1 a 30 s, respetando `Retry-After`, ante cortes de red, 429 y 5xx (r2.dev limita el tráfico). Un 404 no se reintenta.
- El instalador no está firmado: Windows SmartScreen avisará al instalarlo.
