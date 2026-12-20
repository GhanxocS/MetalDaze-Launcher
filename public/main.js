// Busca la última versión en GitHub Releases. Los botones "Descargar" pasan a bajar
// directo el instalador (MetalDaze.Launcher_X.Y.Z_x64-setup.exe) y las etiquetas
// de versión y tamaño se actualizan. Si GitHub no responde, todo sigue funcionando
// con el enlace a releases/latest y los datos escritos en el HTML.
{
  const REPO = "GhanxocS/MetalDaze-Launcher";
  const PATRON_INSTALADOR = /_x64-setup\.exe$/i;

  const ponerTexto = (selector, texto) =>
    document.querySelectorAll(selector).forEach((el) => { el.textContent = texto; });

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

      const version = String(release.tag_name || "").replace(/^v/i, "");
      if (version) {
        ponerTexto(".js-version-tag", `V${version}`);
        ponerTexto(".js-version-largo", `VER. ${version}`);
      }
      const mb = (instalador.size / 1024 / 1024).toFixed(1);
      ponerTexto(".js-tamano", `${mb} MB`);
    } catch {
      // Sin conexión con GitHub: se quedan el enlace y los datos del HTML.
    }
  }

  // Paralaje suave en la captura del hero (solo con mouse y sin "reducir movimiento").
  function prepararParalaje() {
    const marco = document.querySelector(".js-paralaje");
    const quieto = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const conMouse = window.matchMedia("(hover: hover) and (pointer: fine)").matches;
    if (!marco || quieto || !conMouse) return;

    const zona = marco.parentElement;
    zona.addEventListener("mousemove", (e) => {
      const r = zona.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width - 0.5;
      const y = (e.clientY - r.top) / r.height - 0.5;
      marco.style.transform = `perspective(1200px) rotateY(${x * 5}deg) rotateX(${-y * 4}deg) translate(${x * 6}px, ${y * 6}px)`;
    });
    zona.addEventListener("mouseleave", () => { marco.style.transform = ""; });
  }

  document.getElementById("anio").textContent = new Date().getFullYear();
  prepararDescarga();
  prepararParalaje();
}
