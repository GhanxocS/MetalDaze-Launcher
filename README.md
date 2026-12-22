# MetalDaze Web

Web de **MetalDaze Estudio**. Es HTML, CSS y un poco de JavaScript, sin frameworks ni paso de compilación.

Las páginas del estudio siguen el brief: menús estilo Persona 3 Reload en blanco, negro y tonos metálicos. Cada proyecto grande puede tener su propio mundo visual, como Velgrave.

## Qué hay aquí

- `public/index.html`: inicio del estudio.
- `public/proyectos/index.html`: lista de proyectos, con filtro de activos y terminados. Para sumar uno, copia un `<li data-estado="activo">` (o `terminado`).
- `public/proyectos/velgrave/`: página de Velgrave Revampired (historia y roadmap), con su propio CSS. Cada capítulo del roadmap es un `<li class="capitulo">`; con `capitulo--cerrado` se muestra apagado.
- `public/launcher.html`: página del MetalDaze Launcher, servida en `/launcher`.
- `public/tokens.css`: colores, fuentes, tamaños y espacios de toda la web. `public/base.css`: reglas base.
- `public/styles.css`: estilos de las páginas del estudio.
- `public/assets/fuentes/`: Chakra Petch, DM Sans, JetBrains Mono y Grenze Gotisch (licencia SIL OFL 1.1).
- `design.md`: resumen del sistema de diseño; léelo antes de sumar páginas.
- `public/main.js`: botón **Descargar** (busca la última versión en GitHub Releases) y filtro de proyectos.
- `herramientas/aelthorne.py`: dibuja la ilustración de Aelthorne. Uso: `python3 herramientas/aelthorne.py salida.png vista-grande.png` (necesita Pillow).
- `wrangler.jsonc`: configuración para publicarla en Cloudflare Workers como sitio estático.

El instalador nunca pasa por Cloudflare: se descarga desde GitHub. Cuando publiques una versión nueva del launcher, la página la detecta sola.

## Verla en tu computadora

Abre una terminal en esta carpeta y ejecuta:

```
npx serve public
```

Luego entra a la dirección que muestra (normalmente http://localhost:3000).

## Publicarla gratis en Cloudflare

1. Entra a tu panel de Cloudflare y abre **Workers & Pages**.
2. Pulsa **Create** y elige **Import a repository**.
3. Conecta tu cuenta de GitHub y elige el repositorio **MetalDaze-Launcher**.
4. En la rama de producción (production branch) pon **pagina-web**, que es donde vive esta página. Deja el comando de build vacío. El comando de deploy es `npx wrangler deploy` (Cloudflare lo pone solo).
5. Pulsa **Deploy**. En un minuto tendrás la página en una dirección que termina en `.workers.dev`.

Cada vez que subas un cambio a la rama `pagina-web`, Cloudflare vuelve a publicar la página sola. La rama `main` del launcher no se toca.

Si prefieres tener la página en su propio repositorio (por ejemplo `MetalDaze-Web`), crea el repositorio vacío en GitHub y sube ahí el contenido de esta rama; en Cloudflare eliges ese repositorio y la rama `main`.

Si más adelante compras un dominio (por ejemplo `metaldaze.com`), se conecta desde **Settings > Domains & Routes** del mismo Worker.

## Dónde está publicada

La página se publica desde la rama `pagina-web` en el Worker `metaldaze-web` de Cloudflare. Cada cambio que se sube a esta rama genera un deploy nuevo.

El enlace de Discord de la página es `discord.gg/u7Uvb8XxMV`.
