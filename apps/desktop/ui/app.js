const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const state = {
  projects: [],
  templates: [],
  activeProject: null,
  revisions: [],
  mode: 'play', // 'play' | 'edit'
  tool: 'freehand',
  strokes: [],
  pins: [],
  capturedFrameB64: '',
  runtimeErrors: [],
  stagingRevision: null,
};

const el = (id) => document.getElementById(id);
const gameFrame = el('game-frame');
const annCanvas = el('annotation-canvas');
const annCtx = annCanvas.getContext('2d');

function toast(msg, ms = 3200) {
  const t = el('toast');
  t.textContent = msg;
  t.classList.remove('hidden');
  clearTimeout(toast._timer);
  toast._timer = setTimeout(() => t.classList.add('hidden'), ms);
}

function gameUrl(projectId, revisionId) {
  return `http://game.localhost/${projectId}/${revisionId}/index.html`;
}

async function init() {
  state.templates = await invoke('list_templates');
  renderTemplates();
  await refreshProjects();

  const cfg = await invoke('load_ai_config');
  if (cfg) {
    el('cfg-provider').value = cfg.provider || 'antigravity';
    el('cfg-model').value = cfg.model || '';
    el('cfg-apikey').value = cfg.api_key || '';
    el('cfg-baseurl').value = cfg.base_url || '';
  }
  syncProviderUi();
  refreshAgyStatus();

  await listen('pf:job_update', (event) => {
    const job = event.payload;
    const banner = el('job-banner');
    const text = el('job-banner-text');
    const applyBtn = el('btn-apply-staging');

    banner.classList.remove('hidden');
    text.textContent = job.message;

    if (job.status === 'ready' && job.revision) {
      state.stagingRevision = job.revision;
      applyBtn.classList.remove('hidden');
      toast('Nova revisão pronta! Clique em "Aplicar Nova Versão".');
    } else if (job.status === 'failed') {
      applyBtn.classList.add('hidden');
      toast('Erro na IA: ' + job.message, 5000);
    } else {
      applyBtn.classList.add('hidden');
    }
  });

  bindEvents();
  resizeAnnotationCanvas();
}

async function refreshProjects(selectId = null) {
  state.projects = await invoke('list_projects');
  renderProjects();
  if (selectId) {
    const found = state.projects.find((p) => p.id === selectId);
    if (found) await selectProject(found);
  } else if (!state.activeProject && state.projects.length > 0) {
    await selectProject(state.projects[0]);
  }
}

async function selectProject(project) {
  state.activeProject = project;
  state.runtimeErrors = [];
  state.stagingRevision = null;
  el('job-banner').classList.add('hidden');
  updateErrorBadge();
  clearAnnotations();
  setMode('play');

  el('active-project-name').textContent = project.name;
  state.revisions = await invoke('list_revisions', { projectId: project.id });
  const activeRev = state.revisions.find((r) => r.id === project.active_revision_id);
  el('active-revision-badge').textContent = activeRev ? `v${activeRev.number}` : 'v1';

  renderProjects();
  renderRevisions();
  loadViewport(project.id, project.active_revision_id);
}

function loadViewport(projectId, revisionId) {
  // No Windows WebView2, protocolos customizados usam http://<scheme>.localhost/
  const url = gameUrl(projectId, revisionId);
  gameFrame.src = url;
}

function renderProjects() {
  const container = el('projects-list');
  container.innerHTML = '';
  for (const p of state.projects) {
    const div = document.createElement('div');
    div.className = 'list-item' + (state.activeProject?.id === p.id ? ' active' : '');
    div.innerHTML = `<span class="list-item-title">${escapeHtml(p.name)}</span><span class="list-item-tag">${p.dimension.toUpperCase()}</span>`;
    div.onclick = () => selectProject(p);
    container.appendChild(div);
  }
}

function renderTemplates() {
  const container = el('templates-list');
  container.innerHTML = '';
  for (const t of state.templates) {
    const div = document.createElement('div');
    div.className = 'list-item';
    div.innerHTML = `<span class="list-item-title">${escapeHtml(t.name)}</span><span class="list-item-tag">Remix</span>`;
    div.onclick = async () => {
      try {
        const [proj] = await invoke('create_from_template', { templateId: t.id, customName: `${t.name} Remix` });
        await refreshProjects(proj.id);
        toast(`Template "${t.name}" clonado!`);
      } catch (e) {
        toast(String(e));
      }
    };
    container.appendChild(div);
  }
}

function renderRevisions() {
  const container = el('revisions-list');
  container.innerHTML = '';
  for (const r of state.revisions) {
    const isActive = state.activeProject?.active_revision_id === r.id;
    const div = document.createElement('div');
    div.className = 'rev-card' + (isActive ? ' active' : '');
    div.innerHTML = `<strong>v${r.number} ${isActive ? '(Ativa)' : ''}</strong><span>${escapeHtml(r.summary)}</span>`;
    div.onclick = async () => {
      if (isActive) return;
      const updated = await invoke('set_active_revision', { projectId: state.activeProject.id, revisionId: r.id });
      await selectProject(updated);
      toast(`Revertido para v${r.number}`);
    };
    container.appendChild(div);
  }
}

function setMode(next) {
  state.mode = next;
  const isEdit = next === 'edit';
  el('btn-mode-play').classList.toggle('active', !isEdit);
  el('btn-mode-edit').classList.toggle('active', isEdit);
  annCanvas.classList.toggle('hidden', !isEdit);
  el('pins-layer').classList.toggle('hidden', !isEdit);
  el('canvas-toolbar').classList.toggle('hidden', !isEdit);

  if (gameFrame.contentWindow) {
    if (isEdit) {
      gameFrame.contentWindow.postMessage({ type: 'pf:pause' }, '*');
      gameFrame.contentWindow.postMessage({ type: 'pf:capture_frame' }, '*');
      resizeAnnotationCanvas();
    } else {
      gameFrame.contentWindow.postMessage({ type: 'pf:resume' }, '*');
    }
  }
}

function resizeAnnotationCanvas() {
  const rect = annCanvas.parentElement.getBoundingClientRect();
  annCanvas.width = Math.max(1, Math.floor(rect.width));
  annCanvas.height = Math.max(1, Math.floor(rect.height));
  redrawAnnotations();
}

function clearAnnotations() {
  state.strokes = [];
  state.pins = [];
  redrawAnnotations();
  renderPins();
}

function redrawAnnotations() {
  const w = annCanvas.width;
  const h = annCanvas.height;
  annCtx.clearRect(0, 0, w, h);

  for (const s of state.strokes) {
    annCtx.strokeStyle = s.color;
    annCtx.lineWidth = s.width || s.width_px || 4;
    annCtx.lineCap = 'round';
    annCtx.lineJoin = 'round';
    annCtx.beginPath();

    if (s.kind === 'freehand' && s.points.length > 1) {
      annCtx.moveTo(s.points[0].x * w, s.points[0].y * h);
      for (const pt of s.points.slice(1)) annCtx.lineTo(pt.x * w, pt.y * h);
      annCtx.stroke();
    } else if (s.kind === 'circle') {
      annCtx.ellipse(s.center.x * w, s.center.y * h, Math.abs(s.radius_x * w), Math.abs(s.radius_y * h), 0, 0, Math.PI * 2);
      annCtx.stroke();
    } else if (s.kind === 'rect') {
      annCtx.strokeRect(s.origin.x * w, s.origin.y * h, s.width * w, s.height * h);
    } else if (s.kind === 'arrow') {
      const x1 = s.from.x * w, y1 = s.from.y * h, x2 = s.to.x * w, y2 = s.to.y * h;
      annCtx.moveTo(x1, y1);
      annCtx.lineTo(x2, y2);
      const angle = Math.atan2(y2 - y1, x2 - x1);
      annCtx.moveTo(x2, y2);
      annCtx.lineTo(x2 - 16 * Math.cos(angle - 0.45), y2 - 16 * Math.sin(angle - 0.45));
      annCtx.moveTo(x2, y2);
      annCtx.lineTo(x2 - 16 * Math.cos(angle + 0.45), y2 - 16 * Math.sin(angle + 0.45));
      annCtx.stroke();
    }
  }
}

function renderPins() {
  const layer = el('pins-layer');
  const list = el('pins-list');
  layer.innerHTML = '';
  list.innerHTML = '';
  el('pins-count').textContent = state.pins.length;

  if (state.pins.length === 0) {
    list.innerHTML = '<div class="empty-hint">No modo Edit, selecione 📍 e clique no jogo para fixar um comentário.</div>';
    return;
  }

  for (const pin of state.pins) {
    const dot = document.createElement('div');
    dot.className = 'pin-dot';
    dot.style.left = `${pin.position.x * 100}%`;
    dot.style.top = `${pin.position.y * 100}%`;
    dot.textContent = pin.number;
    layer.appendChild(dot);

    const card = document.createElement('div');
    card.className = 'pin-card';
    card.innerHTML = `<strong>Pin #${pin.number}</strong> (${Math.round(pin.position.x * 100)}%, ${Math.round(pin.position.y * 100)}%): ${escapeHtml(pin.comment)}`;
    list.appendChild(card);
  }
}

function updateErrorBadge() {
  const btn = el('btn-autofix');
  el('error-count').textContent = state.runtimeErrors.length;
  btn.classList.toggle('hidden', state.runtimeErrors.length === 0);
}

function bindEvents() {
  window.addEventListener('resize', resizeAnnotationCanvas);

  window.addEventListener('message', (ev) => {
    const data = ev.data;
    if (!data || typeof data !== 'object') return;
    if (data.type === 'pf:frame_captured') {
      state.capturedFrameB64 = data.dataUrl || '';
    } else if (data.type === 'pf:runtime_error') {
      state.runtimeErrors.push(data.message);
      updateErrorBadge();
    }
  });

  el('btn-mode-play').onclick = () => setMode('play');
  el('btn-mode-edit').onclick = () => setMode('edit');

  document.querySelectorAll('[data-tool]').forEach((btn) => {
    btn.onclick = () => {
      document.querySelectorAll('[data-tool]').forEach((b) => b.classList.remove('active'));
      btn.classList.add('active');
      state.tool = btn.dataset.tool;
    };
  });

  el('btn-clear-annotations').onclick = clearAnnotations;

  // Desenho e Pins sobre o Canvas
  let drawing = false;
  let startPt = null;
  let activeStroke = null;

  annCanvas.addEventListener('pointerdown', (e) => {
    const rect = annCanvas.getBoundingClientRect();
    const nx = (e.clientX - rect.left) / rect.width;
    const ny = (e.clientY - rect.top) / rect.height;

    if (state.tool === 'pin') {
      const comment = window.prompt(`Comentário para o Pin #${state.pins.length + 1}:`);
      if (comment && comment.trim()) {
        state.pins.push({ number: state.pins.length + 1, position: { x: nx, y: ny }, comment: comment.trim() });
        renderPins();
      }
      return;
    }

    drawing = true;
    startPt = { x: nx, y: ny };
    const color = el('stroke-color').value;

    if (state.tool === 'freehand') {
      activeStroke = { kind: 'freehand', points: [startPt], color, width: 4 };
    } else if (state.tool === 'circle') {
      activeStroke = { kind: 'circle', center: startPt, radius_x: 0.01, radius_y: 0.01, color, width: 4 };
    } else if (state.tool === 'rect') {
      activeStroke = { kind: 'rect', origin: startPt, width: 0.01, height: 0.01, color, width_px: 4 };
    } else if (state.tool === 'arrow') {
      activeStroke = { kind: 'arrow', from: startPt, to: startPt, color, width: 4 };
    }
    if (activeStroke) state.strokes.push(activeStroke);
  });

  annCanvas.addEventListener('pointermove', (e) => {
    if (!drawing || !activeStroke) return;
    const rect = annCanvas.getBoundingClientRect();
    const nx = (e.clientX - rect.left) / rect.width;
    const ny = (e.clientY - rect.top) / rect.height;

    if (activeStroke.kind === 'freehand') {
      activeStroke.points.push({ x: nx, y: ny });
    } else if (activeStroke.kind === 'circle') {
      activeStroke.radius_x = Math.abs(nx - startPt.x);
      activeStroke.radius_y = Math.abs(ny - startPt.y);
    } else if (activeStroke.kind === 'rect') {
      activeStroke.width = nx - startPt.x;
      activeStroke.height = ny - startPt.y;
    } else if (activeStroke.kind === 'arrow') {
      activeStroke.to = { x: nx, y: ny };
    }
    redrawAnnotations();
  });

  window.addEventListener('pointerup', () => { drawing = false; activeStroke = null; });

  // Enviar edição In-Canvas em background
  el('btn-submit-edit').onclick = async () => {
    if (!state.activeProject) return;
    try {
      await invoke('submit_in_canvas_edit', {
        payload: {
          project_id: state.activeProject.id,
          base_revision_id: state.activeProject.active_revision_id,
          frame_png_base64: state.capturedFrameB64,
          strokes: state.strokes,
          pins: state.pins,
          global_prompt: el('edit-prompt').value,
          runtime_errors: state.runtimeErrors,
        },
      });
      toast('Edição enviada! Você pode continuar jogando enquanto a IA trabalha.');
      setMode('play');
    } catch (e) {
      toast(String(e), 4500);
    }
  };

  el('btn-apply-staging').onclick = async () => {
    if (!state.stagingRevision || !state.activeProject) return;
    const updated = await invoke('set_active_revision', {
      projectId: state.activeProject.id,
      revisionId: state.stagingRevision.id,
    });
    await selectProject(updated);
    toast(`Hot-Swap aplicado: v${state.stagingRevision.number}`);
  };

  el('btn-autofix').onclick = async () => {
    if (!state.activeProject || state.runtimeErrors.length === 0) return;
    toast('Executando Auto-Fix com IA...');
    try {
      const rev = await invoke('autofix_runtime_errors', {
        projectId: state.activeProject.id,
        baseRevisionId: state.activeProject.active_revision_id,
        errors: state.runtimeErrors,
      });
      await refreshProjects(state.activeProject.id);
      toast(`Auto-Fix aplicado (v${rev.number})!`);
    } catch (e) {
      toast(String(e), 4500);
    }
  };

  el('btn-remix').onclick = async () => {
    if (!state.activeProject) return;
    const [proj] = await invoke('remix_project', {
      projectId: state.activeProject.id,
      newName: `${state.activeProject.name} (Remix)`,
    });
    await refreshProjects(proj.id);
    toast('Projeto remixado!');
  };

  el('btn-export').onclick = async () => {
    if (!state.activeProject) return;
    try {
      const info = await invoke('export_project_zip', { projectId: state.activeProject.id });
      toast(`ZIP exportado: ${info}`, 5000);
    } catch (e) {
      toast(String(e));
    }
  };

  // Tabs do inspector
  document.querySelectorAll('[data-tab]').forEach((btn) => {
    btn.onclick = () => {
      document.querySelectorAll('[data-tab]').forEach((b) => b.classList.remove('active'));
      btn.classList.add('active');
      el('tab-edit').classList.toggle('hidden', btn.dataset.tab !== 'edit');
      el('tab-history').classList.toggle('hidden', btn.dataset.tab !== 'history');
    };
  });

  // Modais
  el('btn-new-game').onclick = () => el('modal-new-game').classList.remove('hidden');
  el('btn-settings').onclick = () => {
    el('modal-settings').classList.remove('hidden');
    syncProviderUi();
    refreshAgyStatus();
  };
  el('cfg-provider').onchange = () => {
    syncProviderUi();
    if (el('cfg-provider').value === 'antigravity') refreshAgyStatus();
  };
  document.querySelectorAll('[data-close]').forEach((btn) => {
    btn.onclick = () => el(btn.dataset.close).classList.add('hidden');
  });

  el('btn-save-settings').onclick = async () => {
    await invoke('save_ai_config', {
      config: {
        provider: el('cfg-provider').value,
        model: el('cfg-model').value,
        api_key: el('cfg-apikey').value,
        base_url: el('cfg-baseurl').value || null,
      },
    });
    el('modal-settings').classList.add('hidden');
    toast('Configuração de IA salva!');
  };

  el('btn-confirm-new-game').onclick = async () => {
    const fileInput = el('ng-sketch');
    let sketchB64 = null;
    if (fileInput.files && fileInput.files[0]) {
      sketchB64 = await readFileAsDataUrl(fileInput.files[0]);
    }
    el('modal-new-game').classList.add('hidden');
    toast('Gerando jogo com IA...');
    try {
      const [proj] = await invoke('create_game_with_ai', {
        input: {
          title: el('ng-title').value || 'Novo Jogo IA',
          concept: el('ng-concept').value || 'Jogo arcade divertido com pontuação',
          genre: el('ng-genre').value,
          dimension: el('ng-dimension').value,
          visual_style: el('ng-style').value,
          core_mechanic: el('ng-mechanic').value,
          controls: el('ng-controls').value,
          sketch_png_base64: sketchB64,
        },
      });
      await refreshProjects(proj.id);
      toast(`Jogo "${proj.name}" criado!`);
    } catch (e) {
      toast(String(e), 5000);
    }
  };
}

function readFileAsDataUrl(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
}

function syncProviderUi() {
  const isAgy = el('cfg-provider').value === 'antigravity';
  el('agy-status-box').classList.toggle('hidden', !isAgy);
  el('cfg-apikey').disabled = isAgy;
  el('cfg-apikey').placeholder = isAgy
    ? 'Não necessária (usa sua assinatura do Antigravity via agy login)'
    : 'Cole sua API Key aqui...';
  el('cfg-model').placeholder = isAgy
    ? 'Vazio = modelo padrão da assinatura Antigravity'
    : 'ex: gemini-2.5-flash, gpt-4o, claude-sonnet-4-20250514';
}

async function refreshAgyStatus() {
  const box = el('agy-status-box');
  if (!box) return;
  try {
    const customPath = el('cfg-baseurl').value.trim() || null;
    const status = await invoke('check_antigravity_status', { customPath });
    box.textContent = status.available
      ? `✅ ${status.message} (${status.binary_path})`
      : `⚠️ ${status.message}`;
  } catch (e) {
    box.textContent = `⚠️ Não foi possível verificar o agy CLI: ${e}`;
  }
}

function escapeHtml(str) {
  return String(str).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

init();
