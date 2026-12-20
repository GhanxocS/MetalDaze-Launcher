# MetalDaze Web

Landing del **MetalDaze Launcher**. Es HTML, CSS y un poco de JavaScript, sin frameworks ni paso de compilación.

El diseño sigue el brief de MetalDaze Estudio: menús estilo Persona 3 Reload en blanco, negro y tonos metálicos, con cortes diagonales, líneas HUD de 1px y animaciones rápidas que respetan la opción de reducir movimiento.

## Qué hay aquí

- `public/index.html`: la página (barra superior, inicio con la captura, características, MetalDaze Estudio y pie).
- `public/styles.css`: estilos. La paleta y los tiempos de animación están como variables al principio del archivo.
- `public/main.js`: busca la última versión en GitHub Releases y hace que el botón **Descargar** baje directo el instalador `MetalDaze.Launcher_X.Y.Z_x64-setup.exe`. Si GitHub no responde, el botón lleva a la página de la última versión.
- `public/assets/`: logo y captura sacados del repositorio del launcher. Las fuentes (Chakra Petch, DM Sans y JetBrains Mono) se cargan desde Google Fonts.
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
