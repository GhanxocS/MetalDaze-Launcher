// Busca la última versión publicada en GitHub Releases y hace que los botones
// "Descargar" bajen directo el instalador (MetalDaze.Launcher_X.Y.Z_x64-setup.exe).
// Si GitHub no responde, los botones siguen llevando a la página de la última versión.

const REPO = "GhanxocS/MetalDaze-Launcher";
const PATRON_INSTALADOR = /_x64-setup\.exe$/i;

async function prepararDescarga() {
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!res.ok) return;
    const release = await res.json();
    const instalador = (release.assets || []).find((a) => PATRON_INSTALADOR.test(a.name));
    if (!instalador) return;

    document.querySelectorAll(".js-descarga").forEach((boton) => {
      boton.href = instalador.browser_download_url;
    });

    const version = (release.tag_name || "").replace(/^v/, "");
    const mb = (instalador.size / 1024 / 1024).toFixed(1);
    const info = document.getElementById("info-version");
    if (info && version) {
      info.textContent = `Versión ${version} · ${mb} MB · Windows 10 y 11 (64 bits)`;
    }
  } catch {
    // Sin conexión con GitHub: se queda el enlace a releases/latest.
  }
}

document.getElementById("anio").textContent = new Date().getFullYear();
prepararDescarga();
