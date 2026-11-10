// Genera los vectores de prueba de tauri/src-tauri/src/store_crypto.rs usando
// la librería REAL de la versión Electron (conf 10.2.0, la que trae
// electron-store 8.2.0) y el módulo crypto de Node.
//
// Uso (desde la raíz del repositorio, con node_modules instalado):
//   node tools/cifrado/vectores.mjs
import { createRequire } from 'node:module'
import { mkdtempSync, readFileSync, writeFileSync, mkdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import crypto from 'node:crypto'

const require = createRequire(import.meta.url)
const Conf = require('../../node_modules/electron-store/node_modules/conf').default
const fixtures = resolve('tauri/src-tauri/tests/fixtures')
mkdirSync(fixtures, { recursive: true })

// 1) Sal del esquema de conf 10: Buffer.from(iv.toString())
const sales = []
const fijos = ['fffe8041c328e282007ff09f9810eda0', '00000000000000000000000000000000', 'ffffffffffffffffffffffffffffffff', 'c3a9c3b1e282ace4b8ade69687f09f98', 'edb080eda080f4908080c080e0808041']
for (const iv of fijos) sales.push({ iv, sal: Buffer.from(Buffer.from(iv, 'hex').toString()).toString('hex') })
for (let i = 0; i < 400; i++) {
    const iv = crypto.randomBytes(16)
    sales.push({ iv: iv.toString('hex'), sal: Buffer.from(iv.toString()).toString('hex') })
}
writeFileSync(join(fixtures, 'sales.json'), JSON.stringify(sales))

// 2) Archivos escritos por conf con datos FICTICIOS
const clave = crypto.randomBytes(32).toString('hex')
const casos = []
for (let i = 0; i < 12; i++) {
    const dir = mkdtempSync(join(tmpdir(), 'md-conf-'))
    const store = new Conf({ configName: 'launcher-data', cwd: dir, encryptionKey: clave })
    store.set('configClient', [{ account_selected: i, launcher_config: { theme: 'auto', language: 'es' }, ID: 1 }])
    store.set('accounts', [{ name: `Prueba${i}`, uuid: crypto.randomBytes(16).toString('hex'), meta: { type: 'Mojang', online: false }, nota: 'ñandú áéíóú 🦅', ID: 1 }])
    const archivo = readFileSync(join(dir, 'launcher-data.json'))
    casos.push({ archivo: archivo.toString('hex'), texto: JSON.stringify(store.store, undefined, '\t') })
    rmSync(dir, { recursive: true, force: true })
}
writeFileSync(join(fixtures, 'cifrados.json'), JSON.stringify({ clave, casos }))
console.log(`sales: ${sales.length}, archivos cifrados: ${casos.length}`)
