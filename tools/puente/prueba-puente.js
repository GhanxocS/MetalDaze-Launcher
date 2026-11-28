/**
 * Prueba de src/puente.js sin instalar nada (no llama a puente.instalar).
 *
 * Levanta un servidor local que hace de GitHub, apunta el puente a él con
 * MD_PUENTE_LATEST y comprueba: sin versión Tauri publicada, descarga con la
 * firma buena, instalador alterado, dirección de otro sitio, versión 2.x,
 * espera tras un intento reciente y firma de otra clave.
 *
 * Uso (desde la raíz del repositorio, con un instalador firmado ya generado
 * por tools/publicar/preparar-version.ps1):
 *   npx electron tools/puente/prueba-puente.js
 * Los datos van a una carpeta temporal; no toca %APPDATA%.
 */

const { app } = require('electron');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');

const raiz = path.resolve(__dirname, '..', '..');
const salida = path.join(raiz, 'tools', 'publicar', 'salida');
const latestReal = JSON.parse(fs.readFileSync(path.join(salida, 'latest.json'), 'utf8'));
const instalador = fs.readFileSync(path.join(salida, decodeURIComponent(path.basename(latestReal.platforms['windows-x86_64'].url))));
const alterado = Buffer.from(instalador); alterado[alterado.length - 100] ^= 0xff;

let respuesta = null; // { estado, cuerpo } que devuelve /latest.json
const servidor = http.createServer((req, res) => {
    if (req.url === '/latest.json') {
        if (!respuesta) { res.statusCode = 404; return res.end('Not Found'); }
        res.setHeader('content-type', 'application/json');
        return res.end(JSON.stringify(respuesta));
    }
    const cuerpo = req.url === '/setup.exe' ? instalador : req.url === '/alterado.exe' ? alterado : null;
    if (!cuerpo) { res.statusCode = 404; return res.end(); }
    res.setHeader('content-length', cuerpo.length);
    res.end(cuerpo);
});

let fallos = 0;
function ok(cond, texto) {
    console.log(`${cond ? 'OK   ' : 'FALLO'} ${texto}`);
    if (!cond) fallos++;
}
async function rechaza(promesa, patron, texto) {
    try { await promesa; ok(false, `${texto} (no dio error)`); }
    catch (e) { ok(patron.test(e.message), `${texto}: ${e.message}`); }
}

app.whenReady().then(async () => {
    const datos = fs.mkdtempSync(path.join(os.tmpdir(), 'md-puente-'));
    app.setPath('userData', datos);
    const temporal = fs.mkdtempSync(path.join(os.tmpdir(), 'md-puente-tmp-'));
    app.setPath('temp', temporal);
    await new Promise(r => servidor.listen(0, '127.0.0.1', r));
    const base = `http://127.0.0.1:${servidor.address().port}`;
    process.env.MD_PUENTE_LATEST = `${base}/latest.json`;
    // "app" prueba el código ofuscado que genera build.js (npm run build).
    const carpetaCodigo = process.argv.includes('--app') ? 'app' : 'src';
    console.log(`Probando ${carpetaCodigo}/puente.js`);
    const puente = require(path.join(raiz, carpetaCodigo, 'puente.js'));

    const latest = (url, extra = {}) => ({
        version: latestReal.version,
        platforms: { 'windows-x86_64': { signature: latestReal.platforms['windows-x86_64'].signature, url } },
        ...extra,
    });

    try {
        respuesta = null;
        ok(await puente.comprobar() === null, 'sin latest.json (404) sigue con Electron');

        respuesta = latest(`${base}/setup.exe`, { version: '2.9.0' });
        ok(await puente.comprobar() === null, 'una versión 2.x no se toma como Tauri');

        respuesta = latest(`${base}/setup.exe`);
        const info = await puente.comprobar();
        ok(info && info.tipo === 'instalar' && info.version === latestReal.version, `versión ${latestReal.version} publicada: hay que instalar`);

        let ultimo = null;
        const ruta = await puente.descargar(info, (r, t) => { ultimo = [r, t]; });
        ok(fs.existsSync(ruta) && fs.statSync(ruta).size === instalador.length, `descarga completa (${(instalador.length / 1048576).toFixed(1)} MB)`);
        ok(ultimo && ultimo[0] === instalador.length && ultimo[1] === instalador.length, 'el progreso llega al 100 %');
        ok(!fs.existsSync(ruta + '.part'), 'no queda el archivo parcial');

        await rechaza(puente.descargar({ ...info, url: `${base}/alterado.exe` }, () => {}), /firma/, 'instalador alterado rechazado');
        ok(!fs.readdirSync(path.dirname(ruta)).some(f => f.endsWith('.part')), 'el instalador alterado no queda en disco');

        respuesta = latest('https://ejemplo.invalid/setup.exe');
        await rechaza(puente.comprobar(), /no permitida/, 'dirección de otro sitio rechazada');

        respuesta = latest(`${base}/setup.zip`);
        await rechaza(puente.comprobar(), /no permitida/, 'un archivo que no es .exe se rechaza');

        respuesta = latest(`${base}/setup.exe`);
        fs.writeFileSync(path.join(datos, 'puente.json'), JSON.stringify({ version: latestReal.version, intento: Date.now() }));
        ok(await puente.comprobar() === null, 'tras un intento reciente espera antes de reintentar');
        fs.writeFileSync(path.join(datos, 'puente.json'), JSON.stringify({ version: latestReal.version, intento: Date.now() - 11 * 60 * 1000 }));
        ok((await puente.comprobar())?.tipo === 'instalar', 'pasados 10 minutos vuelve a intentarlo');

        // Clave distinta: misma firma comprobada con una clave pública ajena.
        const otraClave = Buffer.from('untrusted comment: minisign public key: 0000000000000000\n' +
            Buffer.concat([Buffer.from('Ed'), Buffer.alloc(8, 1), Buffer.alloc(32, 7)]).toString('base64') + '\n').toString('base64');
        try { puente.verificarFirma(ruta, info.firma, otraClave); ok(false, 'firma de otra clave aceptada'); }
        catch (e) { ok(/otra clave/.test(e.message), `firma de otra clave rechazada: ${e.message}`); }
    } catch (e) {
        ok(false, `error inesperado: ${e.stack || e}`);
    }

    servidor.close();
    // userData lo tiene abierto Chromium hasta salir; se borra solo la carpeta de descargas.
    fs.rmSync(temporal, { recursive: true, force: true });
    console.log(fallos ? `\n${fallos} fallo(s)` : '\nTodo bien');
    app.exit(fallos ? 1 : 0);
});
