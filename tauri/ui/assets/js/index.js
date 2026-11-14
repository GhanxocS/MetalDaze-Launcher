/**
 * @author Luuxis
 * Luuxis License v1.0 (voir fichier LICENSE pour les détails en FR/EN)
 * Modificado por ITakerMetal
 */

import api from './api.js';
import { config, database } from './utils.js';


class Splash {
    constructor() {
        this.splash = document.querySelector(".splash");
        this.splashMessage = document.querySelector(".splash-message");
        this.splashAuthor = document.querySelector(".splash-author");
        this.message = document.querySelector(".message");
        this.progress = document.querySelector(".progress");
        document.addEventListener('DOMContentLoaded', async () => {
            let databaseLauncher = new database();
            let configClient = await databaseLauncher.readData('configClient');
            let theme = configClient?.launcher_config?.theme || "auto"
            let isDarkTheme = await api.theme.isDark(theme)
            document.body.className = isDarkTheme ? 'dark global' : 'light global';
            if (api.system.platform == 'win32') api.window.setProgressIndeterminate()
            this.startAnimation()
        });
    }

    async startAnimation() {
        let splashes = [
            { "message": "Por que la gallina cruzo la calle...", "author": "ITakerMetal" },
            { "message": "Glorp Glorp Glorp Glorp", "author": "ITakerMetal" },
            { "message": "Iban 2 watonas en una moto", "author": "MetalDaze Estudio" },
            { "message": "Wololo", "author": "MetalDaze Estudio" },
            { "message": "Launcher qliao feo", "author": "ITakerMetal" },
            { "message": "No si ese se murio", "author": "MetalDaze Estudio" },
        ];
        let splash = splashes[Math.floor(Math.random() * splashes.length)];
        this.splashMessage.textContent = splash.message;
        this.splashAuthor.children[0].textContent = "@" + splash.author;
        await sleep(100);
        document.querySelector("#splash").style.display = "block";
        document.body.classList.add("ready");
        await sleep(50);
        // Activa animación de entrada del frame (scale + opacity definida en CSS)
        document.querySelector(".splash-frame").classList.add("visible");
        await sleep(400);
        // Anima el logo (translateY + opacity definida en CSS)
        document.querySelector(".splash-logo-wrap").classList.add("show");
        await sleep(500);
        this.splashMessage.classList.add("opacity");
        this.splashAuthor.classList.add("opacity");
        this.message.classList.add("opacity");
        await sleep(1000);
        this.checkUpdate();
    }

    async checkUpdate() {
        this.setStatus(`Buscando actualizaciones...`);

        // Primero se escucha y después se pregunta: Rust puede contestar antes
        // de que la suscripción esté activa (en Electron el orden no importaba).
        const escuchas = []

        escuchas.push(api.updater.on('updateAvailable', () => {
            this.setStatus(`¡Hay una actualización disponible! Descargando...`);
            if (api.system.platform == 'win32') {
                this.toggleProgress();
                api.updater.start();
            } else {
                return this.dowloadUpdate();
            }
        }))

        escuchas.push(api.updater.on('error', (err) => {
            console.error('Error de actualizacion:', err);
            return this.maintenanceCheck();
        }))

        escuchas.push(api.updater.on('download-progress', (progress) => {
            api.window.setProgress(progress.transferred, progress.total)
            this.setProgress(progress.transferred, progress.total);
        }))

        escuchas.push(api.updater.on('update-not-available', () => {
            console.log("El launcher está actualizado.");
            this.maintenanceCheck();
        }))

        await Promise.all(escuchas.map(dejar => dejar.ready))
        api.updater.check().then().catch(err => {
            console.error('Error al buscar actualizaciones:', err);
            return this.maintenanceCheck();
        });
    }

    getLatestReleaseForOS(os, preferredFormat, asset) {
        return asset.filter(asset => {
            const name = asset.name.toLowerCase();
            const isOSMatch = name.includes(os);
            const isFormatMatch = name.endsWith(preferredFormat);
            return isOSMatch && isFormatMatch;
        }).sort((a, b) => new Date(b.created_at) - new Date(a.created_at))[0];
    }

    async dowloadUpdate() {
        // Rust consulta la última release del repositorio en GitHub (antes: tres
        // peticiones encadenadas con node-fetch desde la UI).
        const latestRelease = (await api.updater.latestRelease()).assets;
        let latest;

        if (api.system.platform == 'darwin') latest = this.getLatestReleaseForOS('mac', '.dmg', latestRelease);
        else if (api.system.platform == 'linux') latest = this.getLatestReleaseForOS('linux', '.appimage', latestRelease);

        this.setStatus(`¡Actualización disponible!<br><div class="download-update">Descargar</div>`);
        document.querySelector(".download-update").addEventListener("click", () => {
            api.shell.openExternal(latest.browser_download_url);
            return this.shutdown("Descargando actualización...");
        });
    }

    async maintenanceCheck() {
        config.GetConfig().then(res => {
            if (res.maintenance) return this.shutdown(res.maintenance_message);
            this.startLauncher();
        }).catch(e => {
            console.error(e);
            return this.shutdown("No se ha detectado ninguna conexión a Internet,<br>inténtalo de nuevo más tarde.");
        })
    }

    startLauncher() {
        this.setStatus(`Iniciando MetalDaze Launcher...`);
        api.window.openMain();
        api.window.close();
    }

    shutdown(text) {
        this.setStatus(`${text}<br>Se cerrará en 5 segundos`);
        let i = 4;
        let interval = setInterval(() => {
            this.setStatus(`${text}<br>Cerrando en ${i--}s`);
            if (i < 0) {
                clearInterval(interval);
                api.window.close();
            }
        }, 1000);
    }

    setStatus(text) {
        this.message.innerHTML = text;
    }

    toggleProgress() {
        if (this.progress.classList.toggle("show")) this.setProgress(0, 1);
    }

    setProgress(value, max) {
        this.progress.value = value;
        this.progress.max = max;
    }
}

function sleep(ms) {
    return new Promise(r => setTimeout(r, ms));
}

document.addEventListener("keydown", (e) => {
    if (e.ctrlKey && e.shiftKey && e.keyCode == 73 || e.keyCode == 123) {
        api.window.openDevTools();
    }
})
new Splash();
