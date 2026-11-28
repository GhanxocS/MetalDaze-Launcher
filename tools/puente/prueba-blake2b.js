/**
 * Compara src/blake2b.js con el blake2b512 de Node (Node lo trae; Electron no).
 * Uso: node tools/puente/prueba-blake2b.js
 */
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');
const { blake2b512 } = require('../../src/blake2b.js');

let fallos = 0;
function igual(datos, texto) {
    const a = blake2b512(datos).toString('hex');
    const b = crypto.createHash('blake2b512').update(datos).digest('hex');
    console.log(`${a === b ? 'OK   ' : 'FALLO'} ${texto}`);
    if (a !== b) fallos++;
}

const abc = blake2b512(Buffer.from('abc')).toString('hex');
const esperado = 'ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923';
console.log(`${abc === esperado ? 'OK   ' : 'FALLO'} vector "abc" del RFC 7693`);
if (abc !== esperado) fallos++;

for (const n of [0, 1, 127, 128, 129, 255, 256, 257, 1000, 65536]) igual(crypto.randomBytes(n), `${n} bytes aleatorios`);

const salida = path.join(__dirname, '..', 'publicar', 'salida');
for (const f of fs.existsSync(salida) ? fs.readdirSync(salida).filter(f => f.endsWith('.exe')) : []) {
    const datos = fs.readFileSync(path.join(salida, f));
    const t = Date.now();
    igual(datos, `${f} (${(datos.length / 1048576).toFixed(1)} MB)`);
    console.log(`      ${Date.now() - t} ms`);
}

console.log(fallos ? `\n${fallos} fallo(s)` : '\nTodo bien');
process.exit(fallos ? 1 : 0);
