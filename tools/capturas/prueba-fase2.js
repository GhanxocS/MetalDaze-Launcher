// Prueba en vivo de los comandos portados en la Fase 2 (tanda 1).
// Se evalúa en la ventana principal con cdp.mjs. Usa una instancia ficticia
// llamada _prueba-fase2 dentro de la carpeta de instancias.
(async () => {
    const api = window.api
    const r = {}
    const nombre = '_prueba-fase2'
    const intento = p => p.then(v => v, e => 'ERROR ' + (e && e.code ? e.code : e))

    r.listaAntes = await intento(api.instances.list())
    r.leeInexistente = await intento(api.instances.readOptions(nombre))
    await api.instances.writeOptions(nombre, 'fov:0.0\nrenderDistance:12')
    r.leeTrasEscribir = await intento(api.instances.readOptions(nombre))
    r.listaDespues = await intento(api.instances.list())
    await api.instances.deleteOptions(nombre)
    r.leeTrasBorrar = await intento(api.instances.readOptions(nombre))
    r.borrarDosVeces = await intento(api.instances.deleteOptions(nombre).then(() => 'ok'))
    r.sinCrashes = await intento(api.instances.openLatestCrashReport(nombre))

    r.nombresRechazados = {}
    for (const malo of ['..', '../../x', 'a\\b', 'C:\\Windows', '']) {
        r.nombresRechazados[JSON.stringify(malo)] = await intento(api.instances.readOptions(malo))
    }
    r.escrituraFuera = await intento(api.instances.writeOptions('..\\..\\fuera', 'x'))

    r.almacenamiento = await intento(api.instances.storageInfo())
    r.capturas = await intento(api.instances.screenshots())
    if (Array.isArray(r.capturas) && r.capturas.length) {
        const url = r.capturas[0].url
        r.capturaCarga = await new Promise(res => { const i = new Image(); i.onload = () => res('carga ' + i.naturalWidth + 'x' + i.naturalHeight); i.onerror = () => res('NO CARGA'); i.src = url })
        // El protocolo asset: no debe servir nada fuera de screenshots/
        const fuera = url.replace(/screenshots.*$/, 'options.txt')
        r.assetFueraDeAlcance = await new Promise(res => { const i = new Image(); i.onload = () => res('PERMITIDO'); i.onerror = () => res('bloqueado'); i.src = fuera })
        r.assetOtroArchivo = await fetch(url.replace(/[^/]*$/, '') .replace(/%5C[^%]*%5Cscreenshots%5C$/i, '') + '..%5C..%5C..%5CMicrosoft%5CWindows%5Cdesktop.ini').then(x => 'respuesta ' + x.status, () => 'bloqueado')
    }

    const instancias = await api.backend.getInstances()
    r.hashes = {}
    for (const inst of instancias) r.hashes[inst.name] = await intento(api.instances.manifestHash(inst.name))
    r.hashInstanciaDesconocida = await intento(api.instances.manifestHash('no-existe'))

    r.textura = await intento(api.skins.fetchTexture('http://textures.minecraft.net/texture/31f477eb1a7beee631c2ca64d06f8f68fa93a3386d04452ab27f43acdf1b60cb').then(d => d.slice(0, 30) + '… (' + d.length + ' caracteres)'))
    r.texturaLocal = await intento(api.skins.fetchTexture('http://127.0.0.1:1420/x.png'))
    r.texturaNoPng = await intento(api.skins.fetchTexture('https://example.com/'))
    r.texturaFile = await intento(api.skins.fetchTexture('file:///C:/Windows/win.ini'))

    // openExternal es de tipo dispara-y-olvida: se prueba el comando directo
    // solo con direcciones que DEBEN rechazarse (no abre nada).
    const crudo = window.__TAURI_INTERNALS__.invoke
    r.enlacesRechazados = {}
    for (const malo of ['file:///C:/Windows/win.ini', 'C:\\Windows\\System32\\calc.exe', 'javascript:alert(1)', 'ms-settings:']) {
        r.enlacesRechazados[malo] = await crudo('shell_open_external', { url: malo }).then(() => 'ABIERTO', e => e.code)
    }
    r.registroInvalido = await intento(api.backend.registerPlayer('no es uuid', 'x'))
    r.noticias = await intento(api.backend.getNews().then(n => Array.isArray(n) ? n.length + ' noticias' : typeof n))
    return JSON.stringify(r, null, 1)
})()
