// Herramienta de verificación: captura de pantalla y evaluación de JS en una
// ventana (Electron o WebView2) a través del puerto de depuración remota.
// Uso: node cdp.mjs <puerto> <coincidencia-url> [--eval "<js>"] [--shot archivo.png] [--wait ms] [--console ms]
import { writeFileSync } from 'node:fs'

// LIMITE: si la ventana no responde (por ejemplo, tapada y sin dibujar), salir en vez de colgarse.
setTimeout(() => { console.log('TIEMPO AGOTADO'); process.exit(3) }, 25000).unref()
const [port, match, ...rest] = process.argv.slice(2)
const opt = {}
for (let i = 0; i < rest.length; i += 2) opt[rest[i].replace(/^--/, '')] = rest[i + 1]

const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json()
const pages = targets.filter(t => t.type === 'page')
// "texto$" = la URL debe terminar en ese texto; si no, basta con que lo contenga.
const target = pages.find(t => match.endsWith('$') ? t.url.endsWith(match.slice(0, -1)) : t.url.includes(match))
if (!target) {
    console.log('Sin coincidencia. Páginas:', pages.map(t => t.url))
    process.exit(2)
}

const ws = new WebSocket(target.webSocketDebuggerUrl)
await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = reject })
let nextId = 1
const pending = new Map()
const events = []
ws.onmessage = msg => {
    const data = JSON.parse(msg.data)
    if (data.id && pending.has(data.id)) { pending.get(data.id)(data); pending.delete(data.id) }
    else if (data.method) events.push(data)
}
const send = (method, params = {}) => new Promise(resolve => {
    const id = nextId++
    pending.set(id, resolve)
    ws.send(JSON.stringify({ id, method, params }))
})
const sleep = ms => new Promise(r => setTimeout(r, ms))

// Una ventana tapada por otra queda "hidden" y congela sus transiciones CSS:
// se trae al frente antes de actuar para que la captura refleje el estado real.
if (opt.front !== 'no') { await send('Page.bringToFront'); await sleep(400) }

if (opt.console) {
    await send('Runtime.enable')
    await send('Log.enable')
    await sleep(Number(opt.console))
    for (const e of events) {
        if (e.method === 'Runtime.consoleAPICalled') {
            console.log(`[${e.params.type}]`, e.params.args.map(a => a.value ?? a.description ?? JSON.stringify(a.preview?.properties?.map(p => `${p.name}:${p.value}`))).join(' '))
        } else if (e.method === 'Runtime.exceptionThrown') {
            const d = e.params.exceptionDetails
            console.log('[EXCEPCIÓN]', d.text, d.exception?.description ?? JSON.stringify(d.exception?.preview?.properties?.map(p => `${p.name}:${p.value}`)))
        } else if (e.method === 'Log.entryAdded') {
            console.log(`[log:${e.params.entry.level}]`, e.params.entry.text, e.params.entry.url ?? '')
        }
    }
}
if (opt.eval) {
    const res = await send('Runtime.evaluate', { expression: opt.eval, awaitPromise: true, returnByValue: true })
    const r = res.result
    console.log('eval →', r.exceptionDetails ? `ERROR: ${r.exceptionDetails.text} ${r.exceptionDetails.exception?.description ?? ''}` : JSON.stringify(r.result.value))
}
// Clic "de verdad" (cuenta como gesto del usuario) en el centro de un elemento.
if (opt.click) {
    const res = await send('Runtime.evaluate', { expression: `(() => { const el = document.querySelector(${JSON.stringify(opt.click)}); if (!el) return null; el.scrollIntoView({ block: 'center' }); const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 } })()`, returnByValue: true })
    const p = res.result.result.value
    if (!p) console.log('clic → elemento no encontrado')
    else {
        for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x: p.x, y: p.y, button: 'left', clickCount: 1 })
        console.log('clic →', Math.round(p.x), Math.round(p.y))
    }
}
if (opt.wait) await sleep(Number(opt.wait))
if (opt.shot) {
    const res = await send('Page.captureScreenshot', { format: 'png' })
    writeFileSync(opt.shot, Buffer.from(res.result.data, 'base64'))
    console.log('captura →', opt.shot)
}
ws.close()
