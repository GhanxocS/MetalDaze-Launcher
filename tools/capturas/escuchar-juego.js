// Registra en window.__juego todos los eventos del lanzamiento, para poder
// consultarlos después con cdp.mjs. Se evalúa una vez antes de pulsar JUGAR.
(async () => {
    const api = window.api
    window.__juego = { eventos: {}, lineas: [], ultimo: {}, cierre: null, error: null, inicio: Date.now() }
    const j = window.__juego
    const listos = []
    for (const nombre of ['check', 'progress', 'speed', 'estimated', 'extract', 'patch', 'data', 'close', 'error']) {
        const dejar = api.game.on(nombre, dato => {
            j.eventos[nombre] = (j.eventos[nombre] || 0) + 1
            if (nombre === 'data') j.lineas.push(String(dato).slice(0, 300))
            else j.ultimo[nombre] = dato
            if (nombre === 'close') j.cierre = { codigo: dato, a: Math.round((Date.now() - j.inicio) / 1000) }
            if (nombre === 'error') j.error = dato
        })
        listos.push(dejar.ready)
    }
    await Promise.all(listos)
    return 'escuchando'
})()
