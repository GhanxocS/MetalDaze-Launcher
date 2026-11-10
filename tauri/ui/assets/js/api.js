/**
 * MetalDaze Launcher — window.api
 *
 * Único puente entre la interfaz y el sistema en la versión Tauri. Reemplaza a
 * todos los require() de Node y a ipcRenderer de la versión Electron.
 * El contrato completo (qué reemplaza cada función y en qué fase se porta)
 * está en docs/api-contract.md — mantener ambos archivos sincronizados.
 */
import { invoke, convertFileSrc } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'

function logApiError(cmd, err) {
    const code = err && err.code ? err.code : 'ERROR'
    const message = err && err.message ? err.message : String(err)
    console.warn(`[api] ${cmd}: ${code} — ${message}`)
}

// Estilo ipcRenderer.invoke: devuelve el resultado o rechaza con { code, message }.
// Un comando sin portar rechaza con code 'NOT_IMPLEMENTED' (nunca datos falsos).
function call(cmd, args) {
    return invoke(cmd, args).catch(err => {
        if (err && err.code === 'NOT_IMPLEMENTED') logApiError(cmd, err)
        throw err
    })
}

// Estilo ipcRenderer.send: "dispara y olvida". Nunca rechaza, igual que el
// original, pero el fallo queda registrado en la consola.
function send(cmd, args) {
    return invoke(cmd, args).then(() => undefined, err => logApiError(cmd, err))
}

// Suscripción a un evento de Rust. Devuelve una función para dejar de escuchar;
// su propiedad .ready es una promesa que se cumple cuando la suscripción ya
// está activa (para no pedir una acción antes de poder oír sus eventos).
function on(event, callback) {
    const pending = listen(event, e => callback(e.payload))
    const unlisten = () => { pending.then(stop => stop()) }
    unlisten.ready = pending.then(() => undefined)
    return unlisten
}

// Constantes resueltas al compilar (vite.config.js). La plataforma la inyecta
// Rust al crear cada ventana (windows.rs), antes de que cargue la página.
// OJO: este módulo no puede usar await de nivel superior. Eso volvería
// asíncrona la carga de todos los módulos que lo importan y la pantalla de
// actualización (index.js) se perdería el evento DOMContentLoaded.
const pkg = __MD_PKG__
const backgrounds = __MD_BACKGROUNDS__
const platform = window.__MD_PLATFORM__

const api = {
    pkg,
    backgrounds,

    window: {
        minimize: () => send('window_minimize'),
        toggleMaximize: () => send('window_toggle_maximize'),
        close: () => send('window_close'),
        hide: () => send('window_hide'),
        show: () => send('window_show'),
        setLoginSize: () => send('window_set_login_size'),
        setHomeSize: () => send('window_set_home_size'),
        setProgress: (progress, size) => send('window_set_progress', { progress, size }),
        setProgressIndeterminate: () => send('window_set_progress_indeterminate'),
        resetProgress: () => send('window_reset_progress'),
        openDevTools: () => send('window_open_devtools'),
        openMain: () => send('window_open_main'),
        onMaximizedChange: callback => on('window-maximized-change', callback),
    },

    theme: {
        isDark: theme => call('theme_is_dark', { theme }),
    },

    paths: {
        userData: () => call('path_user_data'),
        appData: () => call('path_app_data'),
        instances: () => call('path_instances'),
    },

    system: {
        platform,
        memory: () => call('system_memory'),
    },

    db: {
        create: (table, data) => call('db_create', { table, data }),
        read: (table, key = 1) => call('db_read', { table, key }).then(row => row === null ? undefined : row),
        readAll: table => call('db_read_all', { table }),
        update: (table, data, key = 1) => call('db_update', { table, data, key }),
        delete: (table, key = 1) => call('db_delete', { table, key }),
    },

    backend: {
        getConfig: () => call('backend_get_config'),
        getInstances: uuid => call('backend_get_instances', { uuid: uuid || null }),
        getTags: () => call('backend_get_tags'),
        getNews: () => call('backend_get_news'),
        registerPlayer: (uuid, name) => call('backend_register_player', { uuid, name }),
    },

    auth: {
        microsoftLogin: () => call('auth_microsoft_login'),
        microsoftRefresh: account => call('auth_microsoft_refresh', { account }),
        offlineLogin: name => call('auth_offline_login', { name }),
        mojangRefresh: account => call('auth_mojang_refresh', { account }),
        azauthLogin: (email, password, a2f) => call('auth_azauth_login', { email, password, a2f: a2f || null }),
        azauthVerify: account => call('auth_azauth_verify', { account }),
    },

    game: {
        launch: options => call('game_launch', { options }),
        kill: () => send('game_kill'),
        on: (event, callback) => on(`game://${event}`, callback),
    },

    instances: {
        list: () => call('instances_list'),
        readOptions: name => call('instances_read_options', { name }),
        writeOptions: (name, text) => call('instances_write_options', { name, text }),
        deleteOptions: name => call('instances_delete_options', { name }),
        openRoot: () => send('instances_open_root'),
        openFolder: name => send('instances_open_folder', { name }),
        openLatestCrashReport: name => call('instances_open_latest_crash_report', { name }),
        storageInfo: () => call('instances_storage_info'),
        manifestHash: name => call('instances_manifest_hash', { name }),
        // Rust devuelve la ruta de cada captura; aquí se convierte en una URL del
        // protocolo asset:, que solo puede servir instances/*/screenshots/*.
        screenshots: () => call('instances_screenshots').then(shots => shots.map(shot => ({
            instance: shot.instance,
            fileName: shot.fileName,
            mtime: shot.mtime,
            url: convertFileSrc(shot.path),
        }))),
    },

    shell: {
        openExternal: url => send('shell_open_external', { url }),
    },

    dialog: {
        pickJavaExecutable: () => call('dialog_pick_java'),
    },

    server: {
        status: (ip, port) => call('server_status', { ip, port }),
    },

    skins: {
        fetchTexture: url => call('skins_fetch_texture', { url }),
    },

    discord: {
        init: () => send('discord_init'),
        destroy: () => send('discord_destroy'),
    },

    updater: {
        check: () => call('updater_check'),
        start: () => send('updater_start'),
        latestRelease: () => call('updater_latest_release'),
        on: (event, callback) => on(`updater://${event}`, callback),
    },
}

function deepFreeze(obj) {
    for (const value of Object.values(obj)) {
        if (value && typeof value === 'object') deepFreeze(value)
    }
    return Object.freeze(obj)
}
deepFreeze(api)

// ── Arrastre de la ventana ───────────────────────────────────────────────
// Electron movía la ventana con la regla CSS -webkit-app-region (launcher.css
// y panels/home.css). Tauri no la interpreta, así que se replica acá con las
// mismas zonas, sin tocar el CSS ni el HTML.
const DRAG_REGIONS = '.app-titlebar, .home-topnav'
const NO_DRAG_REGIONS = '.frame, .home-topnav .nav-item, .home-topnav .account-chip, .home-topnav .topnav-icon-btn, .home-topnav .social-block-sidebar'

document.addEventListener('mousedown', e => {
    if (e.button !== 0) return
    const target = e.target instanceof Element ? e.target : null
    if (!target || !target.closest(DRAG_REGIONS) || target.closest(NO_DRAG_REGIONS)) return
    e.preventDefault()
    if (e.detail === 2) api.window.toggleMaximize()
    else getCurrentWindow().startDragging().catch(err => logApiError('startDragging', err))
})

window.api = api
export default api
