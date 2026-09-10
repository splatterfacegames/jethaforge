const palette = document.querySelector("[data-palette]");
const paletteInput = document.querySelector("[data-palette-input]");
const openPaletteButton = document.querySelector("[data-open-palette]");
const workbench = document.querySelector(".workbench");
const floatingPanel = document.querySelector("[data-floating-panel]");
const inspectorPanel = document.querySelector(".inspector-panel");

function openPalette() {
  if (!palette) return;
  palette.hidden = false;
  document.body.style.overflow = "hidden";
  window.requestAnimationFrame(() => paletteInput?.focus());
}

function closePalette() {
  if (!palette) return;
  palette.hidden = true;
  document.body.style.overflow = "";
  openPaletteButton?.focus();
}

openPaletteButton?.addEventListener("click", openPalette);
palette?.addEventListener("click", (event) => {
  if (event.target === palette) closePalette();
});

document.addEventListener("keydown", (event) => {
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    openPalette();
  }
  if (event.key === "Escape" && !palette?.hidden) {
    closePalette();
  }
});

document.querySelector("[data-theme-toggle]")?.addEventListener("click", () => {
  workbench?.classList.toggle("is-light");
});

document.querySelector("[data-detach]")?.addEventListener("click", () => {
  const detached = floatingPanel?.classList.toggle("is-visible");
  inspectorPanel?.toggleAttribute("hidden", detached);
  if (floatingPanel) floatingPanel.setAttribute("aria-hidden", String(!detached));

  window.setTimeout(() => {
    floatingPanel?.classList.remove("is-visible");
    inspectorPanel?.removeAttribute("hidden");
    floatingPanel?.setAttribute("aria-hidden", "true");
  }, 2600);
});

document.querySelectorAll("[data-tab]").forEach((tab) => {
  tab.addEventListener("click", () => {
    document.querySelectorAll("[data-tab]").forEach((item) => {
      const active = item === tab;
      item.classList.toggle("is-active", active);
      item.setAttribute("aria-selected", String(active));
    });

    const note = document.querySelector(".viewport-note strong");
    if (!note) return;
    const labels = {
      scene: "character_v07",
      graph: "skin_surface",
      motion: "walk_cycle",
    };
    note.textContent = labels[tab.dataset.tab] ?? labels.scene;
  });
});

const observer = new IntersectionObserver(
  (entries) => {
    entries.forEach((entry) => {
      if (entry.isIntersecting) {
        entry.target.classList.add("is-visible");
        observer.unobserve(entry.target);
      }
    });
  },
  { threshold: 0.14 },
);

document.querySelectorAll(".reveal").forEach((element) => observer.observe(element));

const year = document.querySelector("[data-year]");
if (year) year.textContent = String(new Date().getFullYear());
