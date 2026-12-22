// MetalDaze Estudio
// 1. Los botones .js-descarga bajan directo el instalador de la última versión de GitHub Releases
//    (MetalDaze.Launcher_X.Y.Z_x64-setup.exe) y se actualizan versión y tamaño.
//    Si GitHub no responde, queda el enlace a releases/latest y los datos del HTML.
// 2. Filtro de la página de proyectos.
{
  const REPO = "GhanxocS/MetalDaze-Launcher";
  const PATRON_INSTALADOR = /_x64-setup\.exe$/i;

  const ponerTexto = (selector, texto) =>
    document.querySelectorAll(selector).forEach((el) => { el.textContent = texto; });

  async function prepararDescarga() {
    const botones = document.querySelectorAll(".js-descarga");
    if (!botones.length) return;
    try {
      const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!res.ok) return;
      const release = await res.json();
      const instalador = (release.assets || []).find((a) => PATRON_INSTALADOR.test(a.name));
      if (!instalador) return;
      botones.forEach((boton) => { boton.href = instalador.browser_download_url; });
      const version = String(release.tag_name || "").replace(/^v/i, "");
      if (version) ponerTexto(".js-version-largo", `VER. ${version}`);
      ponerTexto(".js-tamano", `${(instalador.size / 1e6).toFixed(1)}\u00a0MB`);
    } catch {
      // Sin conexión con GitHub: se quedan el enlace y los datos del HTML.
    }
  }

  function prepararFiltros() {
    const grupo = document.querySelector(".filtros");
    if (!grupo) return;
    const lista = document.querySelector(".fichas");
    const botones = grupo.querySelectorAll("button");
    grupo.hidden = false;
    botones.forEach((boton) => boton.addEventListener("click", () => {
      const filtro = boton.dataset.filtro;
      botones.forEach((b) => b.setAttribute("aria-pressed", String(b === boton)));
      let visibles = 0;
      lista.querySelectorAll("li").forEach((li) => {
        li.hidden = filtro !== "todos" && li.dataset.estado !== filtro;
        if (!li.hidden) visibles += 1;
      });
      lista.classList.toggle("fichas--una", visibles < 3);
    }));
  }

  document.getElementById("anio").textContent = new Date().getFullYear();
  prepararDescarga();
  prepararFiltros();
}
