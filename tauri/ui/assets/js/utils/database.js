/**
 * @author Luuxis
 * Luuxis License v1.0 (voir fichier LICENSE pour les détails en FR/EN)
 *
 * Versión Tauri: el archivo launcher-data.json (y su cifrado) lo maneja Rust.
 * Esta clase conserva la misma interfaz que la de Electron (electron-store)
 * para que el resto de la UI no cambie — ver docs/api-contract.md, sección 3.
 */

import api from '../api.js';

class database {
    async createData(tableName, data) {
        // Igual que el original: el objeto recibido queda con su ID nuevo.
        const created = await api.db.create(tableName, data);
        data.ID = created.ID;
        return data;
    }

    async readData(tableName, key = 1) {
        return await api.db.read(tableName, key);
    }

    async readAllData(tableName) {
        return await api.db.readAll(tableName);
    }

    async updateData(tableName, data, key = 1) {
        // Igual que el original: el objeto recibido queda con ID = key.
        data.ID = key;
        await api.db.update(tableName, data, key);
    }

    async deleteData(tableName, key = 1) {
        await api.db.delete(tableName, key);
    }
}

export default database;
