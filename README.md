<div align="center">

<img src="tauri/ui/public/assets/images/icon/icon.png" alt="MetalDaze Launcher" width="100"/>

# MetalDaze Launcher

**Launcher oficial de MetalDaze Estudio para Minecraft Java Edition**

[![Estado](https://img.shields.io/badge/estado-en%20desarrollo-yellow?style=flat-square)](https://github.com/GhanxocS/MetalDaze-Launcher/releases)
[![Versión](https://img.shields.io/github/v/release/GhanxocS/MetalDaze-Launcher?label=versión&style=flat-square)](https://github.com/GhanxocS/MetalDaze-Launcher/releases/latest)
[![Plataforma](https://img.shields.io/badge/plataforma-Windows%2010%2F11-0078D6?style=flat-square&logo=windows)](https://github.com/GhanxocS/MetalDaze-Launcher/releases/latest)
[![Tauri](https://img.shields.io/badge/Tauri-24C8D8?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Licencia](https://img.shields.io/badge/licencia-Luuxis%20License%20v1.0-lightgrey?style=flat-square)](./LICENSE.md)

<br/>

[![Discord](https://img.shields.io/badge/Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/TS8ukADASe)
[![YouTube](https://img.shields.io/badge/YouTube-FF0000?style=for-the-badge&logo=youtube&logoColor=white)](https://www.youtube.com/@MetalDazeEstudio)

</div>

---

## 📸 Vista previa

<!-- PONER SCREENSHOT AQUÍ -->
<!-- Para agregar la screenshot: sube la imagen al repo y reemplaza esta línea por: -->
<!-- ![MetalDaze Launcher](./screenshot.png) -->

<img width="1914" height="1028" alt="imagen" src="https://github.com/user-attachments/assets/8ae758ea-4233-4b65-92b5-767350773274" />



---

## ¿Qué es MetalDaze Launcher?

MetalDaze Launcher es el launcher oficial de **MetalDaze Estudio**, pensado para que jugar a los servidores y modpacks de la comunidad sea simple: iniciás sesión con tu cuenta de Microsoft, elegís la instancia y el launcher se encarga del resto (Java, mods, configuración y actualizaciones).

Desde la **versión 3.0** el launcher está rehecho sobre **[Tauri](https://tauri.app/)** con un núcleo en **Rust**:

- 🪶 **Mucho más liviano** — el instalador pasa de ~110 MB a **~4 MB**.
- 🛡️ **Más seguro** — la interfaz no tiene acceso a tu sistema y las actualizaciones van firmadas: el launcher rechaza cualquier actualización que no venga de MetalDaze Estudio.
- 🔄 **Sin perder nada** — si ya tenías el launcher, se actualiza solo y conserva tus cuentas, instancias, mundos y ajustes.

---

## Características

- 🔐 **Login con Microsoft** — autenticación oficial con cuentas premium de Minecraft; la sesión se mantiene entre reinicios
- 🎮 **Instancias y modpacks** — Forge, NeoForge, Fabric, Quilt y vanilla, con varias instancias en el mismo launcher
- 📦 **Sincronización inteligente** — descarga solo lo que falta, verifica cada archivo y limpia lo que sobra, sin tocar tus mundos ni tu configuración
- ☕ **Java automático** — descarga y usa la versión de Java que necesita cada versión de Minecraft
- 🧭 **Descubrir** — explorá e instalá las instancias disponibles
- 📰 **Noticias** — las novedades del servidor directamente en el launcher
- 🎨 **Skins y capas** — visor 3D, historial local de skins y cambio de capa
- 🖼️ **Media** — galería con las capturas de pantalla de cada instancia
- 🛠️ **Herramientas por instancia** — verificar archivos, iniciar en modo seguro (opciones del juego por defecto), lanzamiento rápido, ver los mods incluidos, abrir la carpeta y doctor de crashes
- ⏹️ **Cancelar descargas** — en cualquier momento; lo ya descargado se aprovecha la próxima vez
- ⏱️ **Tiempo jugado** por instancia
- ⚙️ **Ajustes completos** — RAM, Java, resolución, video y audio, tema y color de acento, almacenamiento
- 🌐 **Español e inglés**
- 🎵 **Discord Rich Presence** — muestra tu actividad en Discord mientras jugás
- ☁️ **Mods desde la nube** — los archivos se sirven desde el CDN de Modrinth y Cloudflare R2, con reintentos automáticos si la conexión falla

---

## Descarga

> Descargá la **última versión** desde **[Releases](https://github.com/GhanxocS/MetalDaze-Launcher/releases/latest)**: el archivo `MetalDaze.Launcher_X.Y.Z_x64-setup.exe` (~4 MB).

- **Requisitos:** Windows 10 u 11 de 64 bits.
- **¿Ya tenías el launcher?** No hace falta descargar nada: al abrirlo se actualiza solo a la versión nueva, conservando tus cuentas e instancias, y el launcher anterior se desinstala automáticamente.
- **Aviso de Windows:** el instalador todavía no está firmado con un certificado, así que Windows puede mostrar *"Windows protegió tu PC"*. Pulsá **Más información → Ejecutar de todas formas**.

Los archivos `MetalDaze-Launcher-win*.exe` y `latest.yml` de las releases son solo para que se actualicen los launchers antiguos (versión 2.x o anterior); no hace falta descargarlos.

---

## Stack técnico

<div align="center">

![Tauri](https://img.shields.io/badge/Tauri-24C8D8?style=for-the-badge&logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![JavaScript](https://img.shields.io/badge/JavaScript-F7DF1E?style=for-the-badge&logo=javascript&logoColor=black)
![HTML5](https://img.shields.io/badge/HTML5-E34F26?style=for-the-badge&logo=html5&logoColor=white)
![CSS3](https://img.shields.io/badge/CSS3-1572B6?style=for-the-badge&logo=css3&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-646CFF?style=for-the-badge&logo=vite&logoColor=white)
![Express](https://img.shields.io/badge/Express-000000?style=for-the-badge&logo=express&logoColor=white)
![Cloudflare](https://img.shields.io/badge/Cloudflare%20R2-F38020?style=for-the-badge&logo=cloudflare&logoColor=white)

</div>

- **[Tauri v2](https://tauri.app/)** + **Rust** — base del launcher de escritorio (interfaz en WebView2)
- **[portablemc](https://github.com/mindstorm38/portablemc)** — instalación y lanzamiento de Minecraft y de los loaders
- **[skinview3d](https://github.com/bs-community/skinview3d)** — visor 3D de skins
- **[Express](https://expressjs.com/)** — backend propio para la configuración, las noticias y las instancias
- **[Cloudflare R2](https://www.cloudflare.com/developer-platform/r2/)** — almacenamiento y distribución de los archivos de las instancias

---

## Para desarrolladores

| Carpeta | Contenido |
|---|---|
| [`tauri/`](./tauri) | El launcher actual: interfaz en `tauri/ui`, núcleo en Rust en `tauri/src-tauri` |
| [`src/`](./src) | El launcher Electron anterior, ahora versión puente 2.9.0 que lleva a los jugadores al launcher nuevo |
| [`docs/`](./docs) | Contrato entre la interfaz y Rust, pruebas de referencia y guía de publicación |
| [`tools/`](./tools) | Scripts de publicación y de pruebas |

Requisitos: [Rust](https://rustup.rs/) (toolchain MSVC), [Node.js](https://nodejs.org/) y WebView2 (incluido en Windows 11).

```bash
cd tauri
npm install
npx tauri dev
```

En desarrollo el launcher usa la carpeta `tauri/data` en lugar de tus datos reales. Para publicar una versión, ver [`docs/publicar.md`](./docs/publicar.md).

---

## Créditos

Este proyecto nació a partir de **[Selvania Launcher](https://github.com/luuxis/Selvania-Launcher)** de **[Luuxis](https://github.com/luuxis)**.

Gracias a Luuxis por construir una base sólida, bien estructurada y de código abierto que hizo posible este proyecto, y por **[minecraft-java-core](https://github.com/luuxis/minecraft-java-core)**, que usaron las versiones anteriores del launcher.

| | |
|---|---|
| 📦 Repositorio original | [Selvania Launcher](https://github.com/luuxis/Selvania-Launcher) |
| 👤 GitHub de Luuxis | [github.com/luuxis](https://github.com/luuxis) |
| 📄 Licencia | [Luuxis License v1.0](./LICENSE.md) |

Gracias también a los autores de [portablemc](https://github.com/mindstorm38/portablemc) (Apache-2.0), [Tauri](https://tauri.app/) y [skinview3d](https://github.com/bs-community/skinview3d).

---

<div align="center">

Desarrollado con dedicación por **MetalDaze Estudio**

[![Discord](https://img.shields.io/badge/Únete%20al%20Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/TS8ukADASe)
[![YouTube](https://img.shields.io/badge/Síguenos%20en%20YouTube-FF0000?style=for-the-badge&logo=youtube&logoColor=white)](https://www.youtube.com/@MetalDazeEstudio)

</div>
