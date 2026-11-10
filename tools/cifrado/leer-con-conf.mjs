// Verificación cruzada: lee con la librería REAL de Electron (conf 10.2.0) una
// base de datos cifrada escrita por Rust, y vuelve a escribirla.
// Uso: node tools/cifrado/leer-con-conf.mjs <carpeta con launcher-data.json y key.txt>
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const require = createRequire(import.meta.url)
const Conf = require('../../node_modules/electron-store/node_modules/conf').default
const dir = process.argv[2]
const store = new Conf({ configName: 'launcher-data', cwd: dir, encryptionKey: readFileSync(join(dir, 'key.txt'), 'utf-8') })
const data = store.store
console.log('tablas:', Object.keys(data).join(', '))
console.log('cuenta:', JSON.stringify(data.accounts?.[0]))
if (process.argv[3] === '--escribir') {
    store.set('escritoPorConf', [{ ok: true, ID: 1 }])
    console.log('conf añadió la tabla escritoPorConf')
}