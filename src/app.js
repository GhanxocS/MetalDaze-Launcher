/**
 * @author Luuxis
 * Luuxis License v1.0 (voir fichier LICENSE pour les détails en FR/EN)
 * Modificado por ITakerMetal
 */

const { app, ipcMain, nativeTheme } = require('electron');
const { Microsoft } = require('minecraft-java-core');
const { autoUpdater } = require('electron-updater');
console.log('[APP] Cargando discordRPC...');
const discordRPC = require('./assets/js/utils/discordRPC.js');
console.log('[APP] discordRPC cargado:', typeof discordRPC);


const path = require('path');
const fs = require('fs');
const Store = require('electron-store');

const puente = require('./puente.js');
const UpdateWindow = require("./assets/js/windows/updateWindow.js");
const MainWindow = require("./assets/js/windows/mainWindow.js");

let dev = process.env.NODE_ENV === 'dev';

if (dev) {
    let appPath = path.resolve('./data/Launcher').replace(/\\/g, '/');
    let appdata = path.resolve('./data').replace(/\\/g, '/');
    if (!fs.existsSync(appPath)) fs.mkdirSync(appPath, { recursive: true });
    if (!fs.existsSync(appdata)) fs.mkdirSync(appdata, { recursive: true });
    app.setPath('userData', appPath);
    app.setPath('appData', appdata)
}

Store.initRenderer();

if (!app.requestSingleInstanceLock()) app.quit();
else app.whenReady().then(() => {
    if (dev) {
        discordRPC.initRPC();
        return MainWindow.createWindow()
    }
    UpdateWindow.createWindow()
    discordRPC.initRPC();
});

ipcMain.on('main-window-open', () => MainWindow.createWindow())
ipcMain.on('main-window-dev-tools', () => MainWindow.getWindow().webContents.openDevTools({ mode: 'detach' }))
ipcMain.on('main-window-dev-tools-close', () => MainWindow.getWindow().webContents.closeDevTools())
ipcMain.on('main-window-close', () => MainWindow.destroyWindow())
ipcMain.on('main-window-reload', () => MainWindow.getWindow().reload())
ipcMain.on('main-window-progress', (event, options) => MainWindow.getWindow().setProgressBar(options.progress / options.size))
ipcMain.on('main-window-progress-reset', () => MainWindow.getWindow().setProgressBar(-1))
ipcMain.on('main-window-progress-load', () => MainWindow.getWindow().setProgressBar(2))
ipcMain.on('main-window-minimize', () => MainWindow.getWindow().minimize())

ipcMain.on('update-window-close', () => UpdateWindow.destroyWindow())
ipcMain.on('update-window-dev-tools', () => UpdateWindow.getWindow().webContents.openDevTools({ mode: 'detach' }))
ipcMain.on('update-window-progress', (event, options) => UpdateWindow.getWindow().setProgressBar(options.progress / options.size))
ipcMain.on('update-window-progress-reset', () => UpdateWindow.getWindow().setProgressBar(-1))
ipcMain.on('update-window-progress-load', () => UpdateWindow.getWindow().setProgressBar(2))

ipcMain.handle('path-user-data', () => app.getPath('userData'))
ipcMain.handle('appData', e => app.getPath('appData'))

ipcMain.on('main-window-maximize', () => {
    if (MainWindow.getWindow().isMaximized()) {
        MainWindow.getWindow().unmaximize();
    } else {
        MainWindow.getWindow().maximize();
    }
})

ipcMain.on('main-window-hide', () => MainWindow.getWindow().hide())
ipcMain.on('main-window-show', () => MainWindow.getWindow().show())

ipcMain.on('main-window-login-size', () => {
    // resizable:true a propósito (ver main-window-maximize): una ventana no
    // resizable rota el maximizado nativo de Windows (la mueve a una esquina
    // en vez de agrandarla), así que la ventana siempre queda resizable y solo
    // cambiamos el tamaño mínimo/actual según la pantalla.
    MainWindow.getWindow().setResizable(true)
    MainWindow.getWindow().setMinimumSize(480, 650)
    MainWindow.getWindow().setSize(480, 650)
    MainWindow.getWindow().center()
})

ipcMain.on('main-window-home-size', () => {
    MainWindow.getWindow().setResizable(true)
    MainWindow.getWindow().setMinimumSize(1280, 720)
    MainWindow.getWindow().setSize(1280, 720)
    MainWindow.getWindow().center()
})

ipcMain.handle('Microsoft-window', async (_, client_id) => {
    return await new Microsoft(client_id).getAuth();
})

ipcMain.on('discord-rpc-destroy', () => {
    discordRPC.destroyRPC();
});

ipcMain.handle('is-dark-theme', (_, theme) => {
    if (theme === 'dark') return true
    if (theme === 'light') return false
    return nativeTheme.shouldUseDarkColors;
})

app.on('window-all-closed', () => {
    discordRPC.destroyRPC();
    app.quit();
});

ipcMain.on('discord-rpc-init', () => {
    discordRPC.initRPC();
});

app.on('before-quit', () => {
    discordRPC.destroyRPC();
});

autoUpdater.autoDownload = false;

// Versión puente (ver puente.js): si ya hay una versión Tauri publicada, la
// actualización es pasar a ella. Usa los mismos eventos que electron-updater
// ('updateAvailable', 'download-progress', 'error'), así que la ventana de
// actualización no cambia. Si algo falla, se sigue con electron-updater.
let puenteInfo = null;

function enviarAVentanaActualizacion(canal, ...args) {
    const updateWindow = UpdateWindow.getWindow();
    if (updateWindow) updateWindow.webContents.send(canal, ...args);
}

async function comprobarPuente() {
    try {
        const info = await puente.comprobar();
        if (!info) return false;
        if (info.tipo === 'abrir') {
            console.log('[Puente] El launcher nuevo ya está instalado, se abre:', info.exe);
            puente.abrir(info.exe);
            app.quit();
            return true;
        }
        console.log('[Puente] Hay launcher nuevo para instalar:', info.version);
        puenteInfo = info;
        enviarAVentanaActualizacion('updateAvailable');
        return true;
    } catch (e) {
        console.error('[Puente] No se pudo comprobar el launcher nuevo:', e);
        return false;
    }
}

ipcMain.handle('update-app', async () => {
    if (await comprobarPuente()) return { puente: true };
    return await new Promise(async (resolve, reject) => {
        autoUpdater.checkForUpdates().then(res => {
            resolve(res);
        }).catch(error => {
            reject({
                error: true,
                message: error
            })
        })
    })
})

autoUpdater.on('update-available', () => {
    enviarAVentanaActualizacion('updateAvailable');
});

ipcMain.on('start-update', async () => {
    if (!puenteInfo) return autoUpdater.downloadUpdate();
    try {
        const ruta = await puente.descargar(puenteInfo, (transferred, total) => {
            enviarAVentanaActualizacion('download-progress', { transferred, total });
        });
        puente.instalar(puenteInfo, ruta);
        app.quit();
    } catch (e) {
        console.error('[Puente] Falló la instalación del launcher nuevo:', e);
        enviarAVentanaActualizacion('error', String(e && e.message || e));
    }
})

autoUpdater.on('update-not-available', () => {
    const updateWindow = UpdateWindow.getWindow();
    if (updateWindow) updateWindow.webContents.send('update-not-available');
});

autoUpdater.on('update-downloaded', () => {
    autoUpdater.quitAndInstall();
});

autoUpdater.on('download-progress', (progress) => {
    const updateWindow = UpdateWindow.getWindow();
    if (updateWindow) updateWindow.webContents.send('download-progress', progress);
})

autoUpdater.on('error', (err) => {
    const updateWindow = UpdateWindow.getWindow();
    if (updateWindow) updateWindow.webContents.send('error', err);
});

// ── Almacenamiento (v1.1) ────────────────────────────────
const os = require('os');
const { shell } = require('electron'); // agregar shell al require de arriba si quieres

const INSTANCES_PATH = path.join(os.homedir(), 'AppData', 'Roaming', '.MetalDaze')

ipcMain.handle('storage-get-instances-path', () => INSTANCES_PATH)

ipcMain.on('storage-open-folder', (event, folderPath) => {
    shell.openPath(folderPath)
})

ipcMain.handle('storage-get-info', async (event, folderPath) => {
    // Recorrido async: la versión anterior usaba readdirSync/statSync de forma
    // recursiva y síncrona, lo que congelaba TODO el proceso principal de Electron
    // (ventanas, IPC, autoUpdater, Discord RPC) mientras recorría carpetas de
    // instancias grandes (mods, assets, runtime de Java, etc.) cada vez que se
    // abría Configuración. Usar fs.promises cede el hilo entre cada entrada.
    async function getFolderSize(dirPath) {
        let total = 0
        let entries
        try {
            entries = await fs.promises.readdir(dirPath, { withFileTypes: true })
        } catch {
            return 0
        }
        for (const entry of entries) {
            const full = path.join(dirPath, entry.name)
            if (entry.isDirectory()) {
                total += await getFolderSize(full)
            } else {
                try { total += (await fs.promises.stat(full)).size } catch {}
            }
        }
        return total
    }

    let diskFree = 0, diskTotal = 0
    try {
        const stat = await fs.promises.statfs(folderPath)
        diskFree  = stat.bfree  * stat.bsize
        diskTotal = stat.blocks * stat.bsize
    } catch {}

    let exists = true
    try { await fs.promises.access(folderPath) } catch { exists = false }

    return {
        instancesSize: exists ? await getFolderSize(folderPath) : 0,
        diskFree,
        diskTotal
    }
})