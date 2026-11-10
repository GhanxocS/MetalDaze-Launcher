# Capturas y comparación de pantallas

Herramientas del checklist de regresión (sección 4 de `MIGRACION.md`). Método y resultados de la Fase 1: `docs/baseline.md`.

- `cdp.mjs`: evalúa JS, hace clic y captura una ventana por su puerto de depuración remota.
  Electron: arrancar con `--remote-debugging-port=9222`. Tauri: variable de entorno
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`.
- `capturar.ps1 -App electron|tauri [-Prefix nombre]`: recorre todas las vistas y guarda las capturas en `shots/`.
  Pone la ventana por encima de las demás mientras dura: una ventana tapada deja de dibujar.
- `diff.ps1 a.png b.png`: porcentaje de píxeles distintos y zona donde difieren.

Ejecutar una app a la vez y con datos de prueba, nunca con los datos reales de un jugador.
