/**
 * @author Luuxis
 * Luuxis License v1.0 (voir fichier LICENSE pour les détails en FR/EN)
 * Modificado por ITakerMetal
 *
 * Versión Tauri: las peticiones al backend las hace Rust (api.backend). La URL
 * base y el dev-token (<userData>/dev-token.txt) ya no pasan por la UI — ver
 * docs/api-contract.md, sección 4.
 */

import api from '../api.js';

// La UI espera los errores con la forma { error: { code, message } } (ver
// launcher.js:errorConnect, que muestra error.code y error.message).
function asLegacyError(err) {
    return {
        error: {
            code: err && err.code ? err.code : 'ERROR',
            message: err && err.message ? err.message : String(err)
        }
    };
}

class Config {
    GetConfig() {
        return api.backend.getConfig().catch(err => { throw asLegacyError(err) });
    }

    // uuid: cuenta activa del launcher — se manda como x-account-uuid para que
    // el backend pueda incluir las instancias whitelistActive:true en las que
    // ese jugador puntual está habilitado (ver server.js). Sin esto, el server
    // no tiene forma de saber quién está pidiendo la lista y esas instancias
    // quedan ocultas para todos salvo con dev-token.
    async getInstanceList(uuid) {
        try {
            return await api.backend.getInstances(uuid);
        } catch (err) {
            console.error(err);
            return [];
        }
    }

    // Catálogo de etiquetas (nombre + color) gestionado desde el panel admin.
    // Público y opcional: si el backend todavía no lo tiene desplegado o la
    // request falla, se resuelve a [] en vez de tumbar el resto del home.
    async getTagsCatalog() {
        try {
            return await api.backend.getTags();
        } catch (e) {
            return [];
        }
    }

    // Rust decide entre /articles y el RSS de config.rss (el argumento se
    // conserva solo por compatibilidad con las llamadas existentes).
    getNews(config) {
        return api.backend.getNews().catch(err => { throw asLegacyError(err) });
    }
}

export default new Config;
