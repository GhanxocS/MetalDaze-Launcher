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
