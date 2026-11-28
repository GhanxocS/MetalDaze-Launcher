import { defineConfig } from 'vite'
import { readFileSync, readdirSync, existsSync } from 'node:fs'
import { resolve, dirname } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))

// Mientras convivan Electron y Tauri, el package.json de la raíz sigue siendo la
// fuente de nombre, URL del backend y repositorio. La versión sale de
// tauri.conf.json: la de la raíz es la de Electron (versión puente 2.x) y la UI
// la compara con la última versión de GitHub. Solo se pasan a la UI los campos
// que usa (ver docs/api-contract.md, api.pkg).
const rootPkg = JSON.parse(readFileSync(resolve(here, '../package.json'), 'utf8'))
const tauriConf = JSON.parse(readFileSync(resolve(here, 'src-tauri/tauri.conf.json'), 'utf8'))
const pkg = {
    name: rootPkg.name,
    version: tauriConf.version,
    url: rootPkg.url,
    repository: rootPkg.repository,
}

// Reemplaza a fs.existsSync/fs.readdirSync de utils.js (setBackground): la UI ya
// no puede leer el disco, así que la lista de fondos se resuelve al compilar.
// null = la carpeta no existe (igual que existsSync === false).
const backgroundsDir = resolve(here, 'ui/public/assets/images/background')
function listBackgrounds(name) {
    const dir = resolve(backgroundsDir, name)
    return existsSync(dir) ? readdirSync(dir) : null
}
const backgrounds = {
    dark: listBackgrounds('dark'),
    light: listBackgrounds('light'),
    easterEgg: listBackgrounds('easterEgg'),
}

export default defineConfig({
    root: 'ui',
    clearScreen: false,
    server: {
        host: '127.0.0.1',
        port: 1420,
        strictPort: true,
    },
    define: {
        __MD_PKG__: JSON.stringify(pkg),
        __MD_BACKGROUNDS__: JSON.stringify(backgrounds),
    },
    build: {
        outDir: '../dist',
        emptyOutDir: true,
        // "assets" ya lo ocupan los archivos estáticos de ui/public (css, fuentes,
        // imágenes); el JS empaquetado va aparte para no mezclarlos.
        assetsDir: 'bundle',
        target: 'es2022',
        rollupOptions: {
            input: {
                index: resolve(here, 'ui/index.html'),
                launcher: resolve(here, 'ui/launcher.html'),
            },
            // La UI usa el nombre de las clases de panel en sus registros
            // ("Initializing Login Panel..."): no dejar que la minificación los cambie.
            output: { keepNames: true },
        },
    },
})
