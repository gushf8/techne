const invoke = window.__TAURI__.core.invoke;

let snapshot = null;
let mcpAudit = null;
let activeRoot = "ALL";
let activeCategory = "ALL";
let activeMcpServer = "ALL";
let searchQuery = "";
let currentPage = 1;
const PAGE_SIZE = 24;
let filteredSkills = [];
let editingPath = "";

const $ = (s) => document.querySelector(s);
const esc = (s) =>
  String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
const escAttr = (s) => esc(s).replace(/\\/g, "\\\\").replace(/'/g, "\\'");
const setStatus = (m) => { $("#status-text").textContent = m; };

const FOLDER_SVG = `<svg class="nav-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>`;

function selectNavRoot(rootKey) {
  activeRoot = rootKey;
  document.querySelectorAll(".nav-item").forEach((b) => {
    b.classList.toggle("active", b.dataset.root === activeRoot);
  });
  if (activeRoot === "MCP_LOGS") {
    $("#skills-view").classList.add("hidden");
    $("#mcp-logs-view").classList.remove("hidden");
    loadMcpAudit();
  } else {
    $("#mcp-logs-view").classList.add("hidden");
    $("#skills-view").classList.remove("hidden");
    $("#view-title").textContent =
      activeRoot === "ALL"
        ? "Bóveda Global de Skills — Techne"
        : activeRoot === "BROKEN"
          ? "Auditoría de Frontmatter YAML"
          : `Raíz: ${activeRoot}`;
    applyFilters();
  }
}

function renderDynamicSidebar() {
  if (!snapshot) return;
  const rc = snapshot.root_counts || {};
  const roots = snapshot.configured_roots || [];

  $("#dynamic-roots-nav").innerHTML = roots
    .map(
      (r) => `
    <button class="nav-item ${activeRoot === r.label ? "active" : ""}" data-root="${esc(r.label)}">
      ${FOLDER_SVG}
      <span>${esc(r.label)}</span>
      <span class="nav-count">${rc[r.label] || 0}</span>
    </button>`
    )
    .join("");

  $("#dynamic-shortcuts").innerHTML = roots
    .map(
      (r) => `
    <button class="nav-link" onclick="window.__techne.openFolder('${escAttr(r.path)}')">Abrir ${esc(r.label)}</button>`
    )
    .join("");

  document.querySelectorAll("#dynamic-roots-nav .nav-item").forEach((btn) => {
    btn.addEventListener("click", () => selectNavRoot(btn.dataset.root));
  });
}

function applyFilters() {
  if (!snapshot) return;
  const q = searchQuery.trim().toLowerCase();
  filteredSkills = snapshot.skills.filter((s) => {
    if (activeRoot === "BROKEN") {
      if (s.frontmatter_valid) return false;
    } else if (activeRoot !== "ALL" && s.root_group !== activeRoot) {
      return false;
    }
    if (activeCategory !== "ALL" && s.category !== activeCategory) return false;
    if (q) {
      const hay = `${s.name} ${s.description} ${s.source_path} ${s.tags.join(" ")}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
  currentPage = 1;
  renderGrid();
}

function renderGrid() {
  const total = filteredSkills.length;
  const totalPages = Math.max(1, Math.ceil(total / PAGE_SIZE));
  currentPage = Math.min(currentPage, totalPages);
  const start = (currentPage - 1) * PAGE_SIZE;
  const slice = filteredSkills.slice(start, start + PAGE_SIZE);

  $("#results-info").textContent = `Mostrando ${slice.length} de ${total} skills coincidentes (Página ${currentPage} de ${totalPages}).`;
  $("#page-label").textContent = `Página ${currentPage} de ${totalPages}`;
  $("#btn-prev").disabled = currentPage <= 1;
  $("#btn-next").disabled = currentPage >= totalPages;

  if (slice.length === 0) {
    $("#skills-grid").innerHTML = `<div class="card-desc">No se encontraron skills con el filtro actual. Usa "Configurar Raíces" para añadir tus carpetas.</div>`;
    return;
  }

  $("#skills-grid").innerHTML = slice
    .map(
      (s) => `
    <article class="skill-card ${s.frontmatter_valid ? "" : "broken"}">
      <div class="skill-top">
        <span class="pill pill-accent">${esc(s.root_group)}</span>
        <span class="pill">${esc(s.category)}</span>
        <span class="pill ${s.frontmatter_valid ? "pill-ok" : "pill-warn"}">${s.frontmatter_valid ? "YAML OK" : "REVISAR"}</span>
      </div>
      <div class="skill-name">${esc(s.name)}</div>
      <div class="skill-desc">${esc(s.description || "Sin descripción registrada en frontmatter.")}</div>
      <div class="skill-path">${esc(s.source_path)}</div>
      <div class="skill-footer">
        <span class="card-desc">${s.directives_count} directivas · ${s.templates_count} plantillas</span>
        <div class="actions-row">
          <button class="btn btn-secondary btn-sm" onclick="window.__techne.openFolder('${escAttr(s.source_path)}')">Carpeta</button>
          <button class="btn btn-primary btn-sm" onclick="window.__techne.openEditor('${escAttr(s.name)}', '${escAttr(s.source_path)}')">Ver / Editar</button>
        </div>
      </div>
    </article>`
    )
    .join("");
}

function renderMcpAudit() {
  if (!mcpAudit) return;
  $("#mcp-kpi-calls").textContent = mcpAudit.total_calls;
  $("#mcp-kpi-active").textContent = mcpAudit.active_servers;
  $("#mcp-kpi-unused").textContent = mcpAudit.unused_configured;
  $("#mcp-kpi-convs").textContent = mcpAudit.transcripts_scanned;
  $("#badge-mcps").textContent = mcpAudit.total_calls;

  $("#mcp-stats-grid").innerHTML = mcpAudit.server_stats
    .map(
      (st) => `
    <div class="mcp-stat-card ${activeMcpServer === st.server ? "selected" : ""}" onclick="window.__techne.filterMcp('${escAttr(st.server)}')">
      <div class="mcp-stat-top">
        <span class="mcp-stat-name">${esc(st.server)}</span>
        <span class="pill ${st.calls > 0 ? "pill-ok" : "pill-warn"}">${st.calls} usos</span>
      </div>
      <div class="card-desc" style="font-size:11.5px;">Último uso: ${esc(st.last_used.replace("T", " ").replace("Z", ""))}</div>
      <div class="card-desc" style="font-size:11px;">${st.top_tools.length ? esc(st.top_tools.join(" · ")) : "Sin invocaciones registradas"}</div>
    </div>`
    )
    .join("");

  const filteredEvents =
    activeMcpServer === "ALL"
      ? mcpAudit.recent_events
      : mcpAudit.recent_events.filter((e) => e.server === activeMcpServer);

  $("#mcp-events-count").textContent = `${filteredEvents.length} eventos mostrados`;

  if (filteredEvents.length === 0) {
    $("#mcp-events-list").innerHTML = `<div class="card-desc">No hay eventos registrados para este servidor MCP.</div>`;
    return;
  }

  $("#mcp-events-list").innerHTML = filteredEvents
    .slice(0, 120)
    .map(
      (ev) => `
    <div class="list-row">
      <div class="list-row-main">
        <div class="list-row-title">
          <span class="pill">${esc(ev.client || "antigravity")}</span>
          <span class="pill pill-accent">${esc(ev.server)}</span>
          <span>${esc(ev.tool)}</span>
          ${ev.duration_ms ? `<span class="pill pill-ok">${ev.duration_ms} ms</span>` : ""}
          <span class="card-desc" style="font-weight:500;">${esc(ev.timestamp.replace("T", " ").replace("Z", ""))}</span>
        </div>
        ${ev.detected_path ? `<div class="list-row-sub">Ruta: ${esc(ev.detected_path)}</div>` : ""}
        <div class="list-row-sub">Args: ${esc(ev.arguments_preview)}</div>
      </div>
      <div class="actions-row">
        ${ev.detected_path ? `<button class="btn btn-secondary btn-sm" onclick="window.__techne.openFolder('${escAttr(ev.detected_path)}')">Abrir carpeta</button>` : ""}
      </div>
    </div>`
    )
    .join("");
}

async function loadMcpAudit() {
  setStatus("Auditando logs de MCP desde Rust...");
  try {
    mcpAudit = await invoke("get_mcp_usage_audit");
    const sel = $("#mcp-filter-select");
    sel.innerHTML =
      `<option value="ALL">Todos los servidores MCP (${mcpAudit.server_stats.length})</option>` +
      mcpAudit.server_stats.map((s) => `<option value="${esc(s.server)}">${esc(s.server)} (${s.calls})</option>`).join("");
    sel.value = activeMcpServer;
    renderMcpAudit();
    setStatus(`Auditoría MCP lista: ${mcpAudit.total_calls} llamadas en ${mcpAudit.transcripts_scanned} conversaciones.`);
  } catch (e) {
    setStatus(`Error cargando logs MCP: ${e}`);
  }
}

async function loadSnapshot() {
  setStatus("Leyendo bóveda Techne desde Rust...");
  try {
    snapshot = await invoke("get_techne_snapshot");
    const rc = snapshot.root_counts || {};
    const hubCount = rc["Hub .gemini"] || 0;

    $("#kpi-total").textContent = snapshot.total_indexed;
    $("#kpi-roots").textContent = (snapshot.configured_roots || []).length;
    $("#kpi-hub").textContent = hubCount;
    $("#kpi-broken").textContent = snapshot.broken_count;

    $("#badge-all").textContent = snapshot.total_indexed;
    $("#badge-broken").textContent = snapshot.broken_count;

    renderDynamicSidebar();

    const cats = Array.from(new Set(snapshot.skills.map((s) => s.category))).sort();
    $("#cat-select").innerHTML =
      `<option value="ALL">Todas las categorías (${cats.length})</option>` +
      cats.map((c) => `<option value="${esc(c)}">${esc(c)}</option>`).join("");

    applyFilters();
    setStatus(`Bóveda cargada: ${snapshot.total_indexed} skills en ${(snapshot.configured_roots || []).length} raíces (${snapshot.broken_count} rotas)`);
  } catch (err) {
    setStatus(`Error: ${err}`);
  }
}

window.__techne = {
  async openFolder(path) {
    try {
      await invoke("open_skill_folder", { sourcePath: path });
    } catch (e) {
      setStatus(`Error: ${e}`);
    }
  },
  filterMcp(server) {
    activeMcpServer = activeMcpServer === server ? "ALL" : server;
    $("#mcp-filter-select").value = activeMcpServer;
    renderMcpAudit();
  },
  addDiscoveredRoot(label, path) {
    try {
      const parsed = JSON.parse($("#roots-textarea").value || '{"roots":[]}');
      const roots = Array.isArray(parsed) ? parsed : (parsed.roots || []);
      const norm = path.replace(/\//g, "\\").toLowerCase();
      if (!roots.some((r) => (r.path || "").replace(/\//g, "\\").toLowerCase() === norm)) {
        roots.push({ label, path: path.replace(/\\/g, "/") });
        $("#roots-textarea").value = JSON.stringify({ roots }, null, 2);
        setStatus(`Raíz agregada al borrador: ${label}. Pulsa "Guardar y Sincronizar".`);
      }
    } catch (e) {
      setStatus(`Error actualizando JSON: ${e}`);
    }
  },
  async openEditor(name, path) {
    editingPath = path;
    $("#editor-title").textContent = name;
    $("#editor-path").textContent = path;
    $("#editor-textarea").value = "Cargando contenido...";
    $("#editor-modal").classList.remove("hidden");
    try {
      const content = await invoke("read_skill_markdown", { sourcePath: path });
      $("#editor-textarea").value = content;
    } catch (e) {
      $("#editor-textarea").value = `Error leyendo archivo: ${e}`;
    }
  },
};

document.addEventListener("DOMContentLoaded", () => {
  document.querySelectorAll(".sidebar > .nav-item").forEach((btn) => {
    btn.addEventListener("click", () => selectNavRoot(btn.dataset.root));
  });

  $("#search-input").addEventListener("input", (e) => {
    searchQuery = e.target.value;
    applyFilters();
  });
  $("#cat-select").addEventListener("change", (e) => {
    activeCategory = e.target.value;
    applyFilters();
  });
  $("#mcp-filter-select").addEventListener("change", (e) => {
    activeMcpServer = e.target.value;
    renderMcpAudit();
  });
  $("#btn-reload-mcps").addEventListener("click", loadMcpAudit);

  $("#btn-prev").addEventListener("click", () => {
    if (currentPage > 1) {
      currentPage--;
      renderGrid();
      document.querySelector(".main-content").scrollTo({ top: 0, behavior: "smooth" });
    }
  });
  $("#btn-next").addEventListener("click", () => {
    currentPage++;
    renderGrid();
    document.querySelector(".main-content").scrollTo({ top: 0, behavior: "smooth" });
  });

  $("#btn-sync").addEventListener("click", async () => {
    setStatus("Sincronizando raíces configuradas con Techne...");
    try {
      await invoke("sync_techne_vault");
      await loadSnapshot();
      setStatus("Sincronización completada.");
    } catch (e) {
      setStatus(`Error en sync: ${e}`);
    }
  });

  $("#btn-config-roots").addEventListener("click", () => {
    const payload = { roots: snapshot?.configured_roots || [] };
    $("#roots-textarea").value = JSON.stringify(payload, null, 2);
    $("#discovered-roots-box").classList.add("hidden");
    $("#roots-modal").classList.remove("hidden");
  });
  $("#btn-roots-discover").addEventListener("click", async () => {
    const box = $("#discovered-roots-box");
    box.classList.remove("hidden");
    box.innerHTML = `<div class="card-desc">Escaneando carpetas con skills en tu PC...</div>`;
    try {
      const found = await invoke("discover_skill_roots");
      if (!found || found.length === 0) {
        box.innerHTML = `<div class="card-desc">No se detectaron carpetas adicionales con SKILL.md.</div>`;
        return;
      }
      box.innerHTML = `<div class="list-table">${found
        .map(
          (r) => `
        <div class="list-row">
          <div class="list-row-main">
            <div class="list-row-title"><span>${esc(r.label)}</span> <span class="pill pill-accent">${r.skill_count} skills</span> ${r.already_configured ? `<span class="pill pill-ok">ACTIVA</span>` : ""}</div>
            <div class="list-row-sub">${esc(r.path)}</div>
          </div>
          ${r.already_configured ? "" : `<button class="btn btn-primary btn-sm" onclick="window.__techne.addDiscoveredRoot('${escAttr(r.label)}', '${escAttr(r.path)}')">Agregar</button>`}
        </div>`
        )
        .join("")}</div>`;
      setStatus(`Auto-descubrimiento completado: ${found.length} carpetas detectadas.`);
    } catch (e) {
      box.innerHTML = `<div class="card-desc">Error escaneando PC: ${esc(e)}</div>`;
    }
  });
  $("#btn-roots-close").addEventListener("click", () => $("#roots-modal").classList.add("hidden"));
  $("#btn-roots-save").addEventListener("click", async () => {
    try {
      const parsed = JSON.parse($("#roots-textarea").value);
      const roots = Array.isArray(parsed) ? parsed : parsed.roots;
      if (!Array.isArray(roots)) throw new Error("El JSON debe tener un arreglo 'roots'.");
      const msg = await invoke("save_configured_roots", { roots });
      $("#roots-modal").classList.add("hidden");
      setStatus(`${msg} — Sincronizando...`);
      await invoke("sync_techne_vault");
      await loadSnapshot();
    } catch (e) {
      setStatus(`Error guardando raíces: ${e}`);
    }
  });

  $("#btn-editor-close").addEventListener("click", () => $("#editor-modal").classList.add("hidden"));
  $("#btn-editor-folder").addEventListener("click", () => {
    if (editingPath) window.__techne.openFolder(editingPath);
  });
  $("#btn-editor-save").addEventListener("click", async () => {
    if (!editingPath) return;
    setStatus("Guardando SKILL.md y re-sincronizando Techne...");
    try {
      await invoke("save_skill_markdown", {
        sourcePath: editingPath,
        content: $("#editor-textarea").value,
      });
      await invoke("sync_techne_vault");
      $("#editor-modal").classList.add("hidden");
      await loadSnapshot();
      setStatus("Skill guardada y bóveda Techne sincronizada.");
    } catch (e) {
      setStatus(`Error al guardar: ${e}`);
    }
  });

  $("#btn-min").addEventListener("click", () => invoke("window_minimize"));
  $("#btn-max").addEventListener("click", () => invoke("window_toggle_maximize"));
  $("#btn-close").addEventListener("click", () => invoke("window_close"));

  loadSnapshot();
  loadMcpAudit();
});
