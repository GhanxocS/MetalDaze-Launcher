// MetalDaze Estudio · páginas del estudio
// 1. Busca la última versión en GitHub Releases: los botones "Descargar" bajan directo
//    el instalador (MetalDaze.Launcher_X.Y.Z_x64-setup.exe) y se actualizan versión y tamaño.
//    Si GitHub no responde, queda el enlace a releases/latest y los datos del HTML.
// 2. Paralaje de la captura del hero.
// 3. Filtro de la página de proyectos.
// 4. Aparición escalonada de las secciones al hacer scroll.
{
  const REPO = "GhanxocS/MetalDaze-Launcher";
  const PATRON_INSTALADOR = /_x64-setup\.exe$/i;
  const quieto = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const ponerTexto = (selector, texto) =>
    document.querySelectorAll(selector).forEach((el) => { el.textContent = texto; });

  async function prepararDescarga() {
    if (!document.querySelector(".js-descarga")) return;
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
      ponerTexto(".js-tamano", `${(instalador.size / 1e6).toFixed(1)} MB`);
    } catch {
      // Sin conexión con GitHub: se quedan el enlace y los datos del HTML.
    }
  }

  function prepararParalaje() {
    const pantalla = document.querySelector(".js-paralaje");
    const conMouse = window.matchMedia("(hover: hover) and (pointer: fine)").matches;
    if (!pantalla || quieto || !conMouse) return;

    const escena = pantalla.closest(".escena");
    escena.addEventListener("mousemove", (e) => {
      const r = escena.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width - 0.5;
      const y = (e.clientY - r.top) / r.height - 0.5;
      pantalla.style.transform =
        `perspective(1400px) rotateY(${x * 6}deg) rotateX(${-y * 5}deg) translate3d(${x * 10}px, ${y * 8}px, 0)`;
    });
    escena.addEventListener("mouseleave", () => { pantalla.style.transform = ""; });
  }

  function prepararFiltros() {
    const grupo = document.querySelector(".filtros");
    if (!grupo) return;
    grupo.hidden = false;
    const botones = grupo.querySelectorAll("button");
    botones.forEach((boton) => boton.addEventListener("click", () => {
      const filtro = boton.dataset.filtro;
      botones.forEach((b) => b.setAttribute("aria-pressed", String(b === boton)));
      document.querySelectorAll(".proy__lista > li").forEach((li) => {
        li.hidden = filtro !== "todos" && li.dataset.estado !== filtro;
      });
    }));
  }

  function prepararRevelado() {
    const items = document.querySelectorAll(".revela");
    document.querySelectorAll(".menu__item").forEach((el, i) => el.style.setProperty("--i", i));
    if (quieto || !("IntersectionObserver" in window)) {
      items.forEach((el) => el.classList.add("visible"));
      return;
    }
    const observador = new IntersectionObserver((entradas) => {
      entradas.forEach((e) => {
        if (e.isIntersecting) {
          e.target.classList.add("visible");
          observador.unobserve(e.target);
        }
      });
    }, { threshold: 0.15, rootMargin: "0px 0px -40px 0px" });
    items.forEach((el) => observador.observe(el));
  }

  document.getElementById("anio").textContent = new Date().getFullYear();
  prepararDescarga();
  prepararParalaje();
  prepararFiltros();
  prepararRevelado();
}
