/**
 * Versión puente Electron -> Tauri (proceso principal).
 *
 * electron-updater no sabe instalar el launcher Tauri, así que esta última
 * versión de Electron lo hace por su cuenta:
 *   1. Lee latest.json de la última versión de GitHub (el archivo del
 *      actualizador de Tauri). Si no existe todavía, no hace nada y el
 *      launcher sigue con electron-updater como siempre.
 *   2. Si el launcher Tauri ya está instalado, lo abre y se cierra.
 *   3. Si no, descarga el instalador, comprueba su firma con la clave pública
 *      del actualizador de Tauri (la misma de tauri.conf.json), lo ejecuta en
 *      modo pasivo y se cierra. El instalador de Tauri desinstala después este
 *      launcher (tauri/src-tauri/windows/hooks.nsh). Los datos del jugador
 *      (%APPDATA%\MetalDaze-Launcher) no se tocan: Tauri los lee tal cual.
 *
 * Cualquier fallo devuelve un error y el launcher sigue funcionando como
 * Electron: nunca se deja al jugador sin launcher.
 */

const { app, net } = require('electron');
const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFile, spawn } = require('child_process');
const { blake2b512 } = require('./blake2b.js');

const REPO = 'GhanxocS/MetalDaze-Launcher';
const LATEST_JSON = `https://github.com/${REPO}/releases/latest/download/latest.json`;
const PREFIJO_DESCARGA = `https://github.com/${REPO}/releases/download/`;

// Clave pública del actualizador de Tauri (plugins.updater.pubkey en
// tauri/src-tauri/tauri.conf.json). Si se cambia allí, cambiarla aquí.
const CLAVE_PUBLICA = 'dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDg5MkU0MDRGQzYzMEVCMDcKUldRSDZ6REdUMEF1aVZKTm9mRVhRUVhmSis4ditQT0JmalJudndic1FHUFBzUmhvRFcyd09qaXAK';

// Clave de desinstalación que escribe el instalador NSIS de Tauri (lleva el
// productName de tauri.conf.json).
const CLAVE_TAURI = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\MetalDaze Launcher';

const TAMANO_MAXIMO = 200 * 1024 * 1024;
const ESPERA_REINTENTO = 10 * 60 * 1000;

// Solo para pruebas: otra dirección de latest.json. Las descargas deben
// estar en el mismo origen y la firma se comprueba igual.
const LATEST_PRUEBA = process.env.MD_PUENTE_LATEST || null;

function archivoEstado() {
    return path.join(app.getPath('userData'), 'puente.json');
}

function leerEstado() {
    try { return JSON.parse(fs.readFileSync(archivoEstado(), 'utf8')); } catch { return {}; }
}

function guardarEstado(estado) {
    try { fs.writeFileSync(archivoEstado(), JSON.stringify(estado)); } catch {}
}

// "3.0.1" -> [3, 0, 1]; null si no es una versión x.y.z.
function partesVersion(v) {
    const m = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(String(v || '').trim());
    return m ? m.slice(1).map(Number) : null;
}

function comparar(a, b) {
    for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] - b[i];
    return 0;
}

async function pedir(url, ms) {
    const control = new AbortController();
    const temporizador = setTimeout(() => control.abort(), ms);
    try {
        return await net.fetch(url, { signal: control.signal, cache: 'no-store' });
    } finally {
        clearTimeout(temporizador);
    }
}

// ── Firma minisign (formato del actualizador de Tauri) ──────────────────────
// La clave y la firma vienen en base64 del texto de minisign. Clave: 'Ed' +
// id (8 bytes) + clave Ed25519 (32). Firma: 'ED' (prehash BLAKE2b-512) o 'Ed'
// + id (8) + firma (64), más una firma global sobre firma + comentario
// de confianza.

function lineas(b64) {
    return Buffer.from(String(b64).trim(), 'base64').toString('utf8').split(/\r?\n/);
}

function claveEd25519(crudo) {
    const der = Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), crudo]);
    return crypto.createPublicKey({ key: der, format: 'der', type: 'spki' });
}

function verificarFirma(rutaArchivo, firmaB64, claveB64 = CLAVE_PUBLICA) {
    const clave = Buffer.from(lineas(claveB64)[1], 'base64');
    if (clave.length !== 42 || clave.toString('latin1', 0, 2) !== 'Ed') throw new Error('clave pública no válida');
    const idClave = clave.subarray(2, 10);
    const pk = claveEd25519(clave.subarray(10));

    const l = lineas(firmaB64);
    const firma = Buffer.from(l[1] || '', 'base64');
    if (firma.length !== 74) throw new Error('firma con formato no válido');
    const algoritmo = firma.toString('latin1', 0, 2);
    if (!firma.subarray(2, 10).equals(idClave)) throw new Error('la firma es de otra clave');
    const sig = firma.subarray(10);

    const datos = fs.readFileSync(rutaArchivo);
    let mensaje;
    if (algoritmo === 'ED') mensaje = blake2b512(datos); // Electron (BoringSSL) no trae blake2b512
    else if (algoritmo === 'Ed') mensaje = datos;
    else throw new Error('algoritmo de firma desconocido');
    if (!crypto.verify(null, mensaje, pk, sig)) throw new Error('la firma del instalador no es válida');

    const prefijo = 'trusted comment: ';
    if (!l[2] || !l[2].startsWith(prefijo)) throw new Error('firma sin comentario de confianza');
    const comentario = Buffer.from(l[2].slice(prefijo.length), 'utf8');
    const global = Buffer.from(l[3] || '', 'base64');
    if (!crypto.verify(null, Buffer.concat([sig, comentario]), pk, global)) throw new Error('la firma global no es válida');
}

// ── Launcher Tauri instalado ────────────────────────────────────────────────

function leerRegistro(valor) {
    return new Promise(resolve => {
        execFile('reg', ['query', CLAVE_TAURI, '/v', valor], { windowsHide: true }, (err, salida) => {
            if (err) return resolve(null);
            const m = new RegExp(`${valor}\\s+REG_\\w+\\s+(.*)`).exec(salida);
            resolve(m ? m[1].trim() : null);
        });
    });
}

async function tauriInstalado() {
    const version = partesVersion(await leerRegistro('DisplayVersion'));
    const carpeta = (await leerRegistro('InstallLocation') || '').replace(/^"|"$/g, '');
    const binario = await leerRegistro('MainBinaryName');
    if (!version || !carpeta || !binario || !/^[\w.-]+\.exe$/i.test(binario)) return null;
    const exe = path.join(carpeta, binario);
    return fs.existsSync(exe) ? { version, exe } : null;
}

// Windows 10 en ARM no emula programas x64 (Windows 11 sí, desde la
// compilación 22000). Ahí no se migra: el launcher Tauri no arrancaría.
function plataformaCompatible() {
    if (process.platform !== 'win32') return false;
    if (process.arch === 'arm64') return Number(os.release().split('.')[2]) >= 22000;
    return true;
}

// ── API para app.js ─────────────────────────────────────────────────────────

/**
 * Comprueba si hay que pasar a Tauri.
 * Devuelve null (seguir con Electron), { tipo: 'abrir', exe } o
 * { tipo: 'instalar', version, url, firma }.
 */
async function comprobar() {
    if (!plataformaCompatible()) return null;

    const res = await pedir(LATEST_PRUEBA || LATEST_JSON, 15000);
    if (res.status === 404) return null; // todavía no hay versión Tauri publicada
    if (!res.ok) throw new Error(`latest.json respondió ${res.status}`);
    const datos = await res.json();

    const version = partesVersion(datos.version);
    const plataforma = datos.platforms && datos.platforms['windows-x86_64'];
    if (!version || version[0] < 3 || !plataforma) return null;

    const url = String(plataforma.url || '');
    const prefijo = LATEST_PRUEBA ? new URL(LATEST_PRUEBA).origin + '/' : PREFIJO_DESCARGA;
    if (!url.startsWith(prefijo) || !/\.exe$/i.test(new URL(url).pathname)) throw new Error('dirección del instalador no permitida');
    if (typeof plataforma.signature !== 'string' || !plataforma.signature) throw new Error('latest.json sin firma');

    const instalado = await tauriInstalado();
    if (instalado && comparar(instalado.version, version) >= 0) return { tipo: 'abrir', exe: instalado.exe };

    // Si el instalador de esta versión ya se ejecutó hace poco y Tauri no
    // quedó instalado (por ejemplo, el jugador lo canceló), se espera un rato
    // antes de reintentar para no cerrar el launcher en cada arranque.
    const estado = leerEstado();
    if (estado.version === datos.version && Date.now() - (estado.intento || 0) < ESPERA_REINTENTO) return null;

    return { tipo: 'instalar', version: datos.version, url, firma: plataforma.signature };
}

/** Descarga el instalador a un temporal, comprueba la firma y devuelve la ruta. */
async function descargar(info, alProgresar) {
    const res = await pedir(info.url, 10 * 60 * 1000);
    if (!res.ok || !res.body) throw new Error(`descarga respondió ${res.status}`);
    const total = Number(res.headers.get('content-length')) || 0;
    if (total > TAMANO_MAXIMO) throw new Error('instalador demasiado grande');

    const carpeta = path.join(app.getPath('temp'), 'metaldaze-puente');
    fs.mkdirSync(carpeta, { recursive: true });
    const destino = path.join(carpeta, `MetalDaze-Launcher-${info.version}-setup.exe`);
    const parcial = destino + '.part';

    const salida = fs.createWriteStream(parcial);
    let recibido = 0;
    try {
        for await (const trozo of res.body) {
            recibido += trozo.length;
            if (recibido > TAMANO_MAXIMO) throw new Error('instalador demasiado grande');
            if (!salida.write(trozo)) await new Promise(r => salida.once('drain', r));
            alProgresar(recibido, total || recibido);
        }
        await new Promise((resolve, reject) => salida.end(err => err ? reject(err) : resolve()));
    } catch (e) {
        salida.destroy();
        fs.rmSync(parcial, { force: true });
        throw e;
    }

    try {
        verificarFirma(parcial, info.firma);
    } catch (e) {
        fs.rmSync(parcial, { force: true });
        throw e;
    }
    fs.renameSync(parcial, destino);
    return destino;
}

/** Ejecuta el instalador (pasivo: barra de progreso y sin preguntas; /R abre el launcher al terminar). */
function instalar(info, ruta) {
    guardarEstado({ version: info.version, intento: Date.now() });
    spawn(ruta, ['/P', '/R'], { detached: true, stdio: 'ignore', windowsHide: false }).unref();
}

function abrir(exe) {
    spawn(exe, [], { detached: true, stdio: 'ignore', cwd: path.dirname(exe) }).unref();
}

module.exports = { comprobar, descargar, instalar, abrir, verificarFirma };
