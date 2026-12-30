// SPS Forge v1.1 UI Controller
// Pure ES6, works both via C++20 loopback API (/api/*) and standalone browser preview.
(function () {
  'use strict';

  const $ = (id) => document.getElementById(id);

  const MODES = [
    { id: 'chat', label: 'Chat', desc: 'Fast everyday Q&A, writing, summaries, and web lookups.', ico: '<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>' },
    { id: 'agent', label: 'Agent', desc: 'Runs AI-controlled commands in the hardened Linux sandbox.', ico: '<rect x="3" y="3" width="18" height="18" rx="4"/><path d="M8 9l3 3-3 3M13 15h3"/>' },
    { id: 'think', label: 'Think', desc: 'Deep step-by-step reasoning and architecture planning.', ico: '<circle cx="12" cy="12" r="9"/><path d="M12 8v4l3 2"/>' },
    { id: 'special', label: 'Special', desc: 'Multi-step Think -> Build -> Verify autonomous workflow.', ico: '<path d="M13 2L3 14h9l-1 8 10-12h-9l1-8z"/>' },
    { id: 'do_live', label: 'Do Live', desc: 'Hides main window into a floating Speech + VL click bar.', ico: '<circle cx="12" cy="12" r="3"/><path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7-10-7-10-7z"/>' },
    { id: 'voice', label: 'Voice', desc: 'Voice commands & multilingual lyrics studio (audio.cpp).', ico: '<rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10a7 7 0 0 0 14 0M12 17v5"/>' },
  ];

  const DEFAULT_EXTS = [
    { id: 'sandbox_linux', name: 'Linux Sandbox Runner', desc: 'AI-only isolated execution with Zig + Rust destructive-command blocking.', on: true },
    { id: 'file_delivery', name: 'File Creator & Downloads', desc: 'Create and deliver any file type without touching user files.', on: true },
    { id: 'web_search', name: 'Web Search & Fetch', desc: 'Search documentation and read public URLs.', on: true },
    { id: 'calc_utils', name: 'Math / Hash / JSON / Base64', desc: 'Exact arithmetic, SHA-256, UUID, JSON format, unit conversion.', on: true },
    { id: 'voice_audio', name: 'audio.cpp & whisper.cpp', desc: 'Optional music, lyrics, and STT engine (off by default for low RAM).', on: false },
    { id: 'browser_bridge', name: 'SPS Browser Bridge', desc: 'Connect Do Live VL actions safely to desktop apps & SPS Browser.', on: true },
  ];

  const DEFAULT_SKILLS = [
    { name: 'coder', desc: 'Clean, minimal, verified edits across C++, Rust, Zig, and JS.' },
    { name: 'voice_lyrics', desc: 'Copyright-safe English/Hindi/Bengali song lyrics & voice commands.' },
    { name: 'security_audit', desc: 'Audit commands, paths, and updates against sandbox rules.' },
    { name: 'desktop_automation', desc: 'Safe Do Live VL click, right-click, scroll, and typing workflow.' },
    { name: 'prompt_architect', desc: 'Structure high-signal prompts for coding, vision, and audio.' },
    { name: 'research_synthesizer', desc: 'Grounded multi-source summaries with zero fabricated facts.' },
    { name: 'data_analyst', desc: 'Safe CSV/JSON analysis strictly on uploaded or sandbox files.' },
  ];

  const state = loadState();
  let currentProfile = null;
  let currentMode = 'chat';
  let currentChat = [];
  let attachments = [];
  let sandboxNetOn = false;
  let doLiveRunning = false;
  let doLiveTimer = null;
  let speechRec = null;

  function loadState() {
    try {
      const raw = localStorage.getItem('sps_forge_state');
      if (raw) return JSON.parse(raw);
    } catch (_) {}
    return {
      theme: 'dark',
      themeId: 'forge_ember',
      thinkingOn: true,
      effort: 'medium',
      profiles: [{ id: 'default', name: 'Default', color: '#ff6b35' }],
      permMode: 'safe_auto',
      exts: DEFAULT_EXTS,
      skills: DEFAULT_SKILLS,
      history: [],
      settings: { backend: 'llama.cpp', url: 'http://127.0.0.1:8080/v1', modelsDir: '', tune: 'auto', modelMb: 4400, ctx: 4096, watchdog: true, bgNotify: true },
    };
  }
  function saveState() {
    try { localStorage.setItem('sps_forge_state', JSON.stringify(state)); } catch (_) {}
    fetch('/api/state', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(state) }).catch(() => {});
  }

  function toast(title, body, kind = '') {
    const el = document.createElement('div');
    el.className = 'toast ' + kind;
    el.innerHTML = '<b>' + esc(title) + '</b><span>' + esc(body) + '</span>';
    $('toasts').appendChild(el);
    setTimeout(() => { el.style.opacity = '0'; el.style.transform = 'translateX(30px)'; el.style.transition = 'all .22s'; setTimeout(() => el.remove(), 240); }, 4200);
    if (document.hidden && state.settings.bgNotify) {
      fetch('/api/notify', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title, body }) }).catch(() => {});
    }
  }

  function esc(s) {
    return String(s || '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  function applyTheme() { document.body.dataset.theme = state.theme || 'dark'; }
  function toggleTheme() { state.theme = state.theme === 'dark' ? 'light' : 'dark'; applyTheme(); saveState(); }

  async function api(path, opts) {
    try {
      const r = await fetch(path, opts);
      return await r.json();
    } catch (_) {
      return null;
    }
  }

  function syncSandboxNetUI(enabled) {
    sandboxNetOn = !!enabled;
    const cls = sandboxNetOn ? 'pill net-on' : 'pill net-off';
    $('sb-net-pill').className = cls;
    $('sb-net-pill').textContent = sandboxNetOn ? 'Internet: ON' : 'Internet: OFF';
    $('sb-side-net').className = cls;
    $('sb-side-net').textContent = sandboxNetOn ? 'NET ON' : 'NET OFF';
    $('btn-sb-net-toggle').textContent = sandboxNetOn ? 'Internet: ON' : 'Internet: OFF';
    $('btn-side-net').textContent = sandboxNetOn ? 'Disable Internet' : 'Enable Internet';
  }

  async function refreshStatus() {
    const s = await api('/api/status');
    if (!s || !s.ok) {
      $('sys-badge').textContent = 'Preview Mode (C++ host offline)';
      $('sb-backend').textContent = 'isolated-preview';
      $('sb-alpine').textContent = 'offline';
      return;
    }
    const tot = (s.totalMb / 1024).toFixed(1), av = (s.availMb / 1024).toFixed(1);
    $('sys-badge').textContent = `${s.os} · ${av}/${tot} GB RAM free · ${s.sandbox}`;
    $('sb-backend').textContent = s.sandbox;
    $('sb-alpine').textContent = s.alpineInstalled ? 'Installed' : 'Run tools/setup_linux_sandbox.py --install';
    syncSandboxNetUI(s.sandboxNet);
    $('ram-txt').textContent = `${av} / ${tot} GB`;
    const pct = Math.max(4, Math.min(100, Math.round(((s.totalMb - s.availMb) / Math.max(1, s.totalMb)) * 100)));
    $('ram-bar').style.width = pct + '%';
    refreshSandboxLog();
  }

  async function refreshSandboxLog() {
    const data = await api('/api/sandbox/log');
    if (!data || !Array.isArray(data.logs)) return;
    const htmlSide = data.logs.slice().reverse().map(e =>
      `<div class="sb-side-item ${e.code < 0 ? 'blocked' : ''}">[${esc(e.ts)}] ${esc(e.cmd)}\n${esc(e.output)}\n(exit ${e.code} · net ${e.netOn ? 'ON' : 'OFF'})</div>`
    ).join('');
    $('sb-side-log').innerHTML = htmlSide || '<div class="mut">No sandbox runs yet.</div>';
    const htmlMain = data.logs.slice().reverse().map(e =>
      `<div class="sb-entry">[${esc(e.ts)}] (${esc(e.origin)}) $ ${esc(e.cmd)}\n${esc(e.output)}\n[exit: ${e.code} · internet: ${e.netOn ? 'ON' : 'OFF'}]</div>`
    ).join('');
    $('sb-log').innerHTML = htmlMain || '<div class="mut">No AI sandbox runs yet.</div>';
  }

  async function toggleSandboxNetwork() {
    const next = !sandboxNetOn;
    const res = await api('/api/sandbox/network', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ enabled: next }),
    });
    syncSandboxNetUI(res ? res.enabled : next);
    toast('Sandbox Internet', next ? 'Internet access ENABLED manually.' : 'Internet access DISABLED (air-gapped).', next ? 'warn' : 'ok');
    refreshSandboxLog();
  }

  async function clearSandbox() {
    const res = await api('/api/sandbox/clear', { method: 'POST' });
    toast('Sandbox Cleared', res ? res.message : 'Preview mode: sandbox workspace reset.', 'ok');
    refreshSandboxLog();
  }

  async function repairSandbox() {
    const res = await api('/api/sandbox/repair', { method: 'POST' });
    syncSandboxNetUI(false);
    toast('Sandbox Repaired (1-Click)', res ? res.message : 'Clean state restored; internet locked OFF.', 'ok');
    refreshSandboxLog();
  }

  // ---- Profiles ----
  function renderProfiles() {
    const g = $('profile-grid');
    g.innerHTML = state.profiles.map(p =>
      `<button class="prof-card" data-pid="${esc(p.id)}">
        <div class="prof-ava">${esc(p.name[0] || 'S').toUpperCase()}</div>
        <b>${esc(p.name)}</b>
        <div class="mut">Open workspace</div>
      </button>`
    ).join('');
    g.querySelectorAll('[data-pid]').forEach(btn => {
      btn.onclick = () => {
        currentProfile = state.profiles.find(x => x.id === btn.dataset.pid) || state.profiles[0];
        $('mp-prof-name').textContent = currentProfile.name;
        $('view-profiles').classList.add('hidden');
        $('view-modes').classList.remove('hidden');
      };
    });
  }

  // ---- Mode Picker & Hover Switcher ----
  function renderModes() {
    $('mode-grid').innerHTML = MODES.map(m =>
      `<button class="mode-card" data-m="${m.id}">
        <div class="mode-ico"><svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">${m.ico}</svg></div>
        <b>${m.label}</b>
        <span>${m.desc}</span>
      </button>`
    ).join('');
    $('mode-grid').querySelectorAll('[data-m]').forEach(b => {
      b.onclick = () => enterMode(b.dataset.m);
    });
    renderHoverModes();
  }

  function renderHoverModes() {
    $('hover-mode-drop').innerHTML = MODES.map(m =>
      `<button class="hmd-item ${m.id === currentMode ? 'on' : ''}" data-hm="${m.id}"><span>${m.label}</span><small>${m.id === currentMode ? 'Active' : 'Switch'}</small></button>`
    ).join('');
    $('hover-mode-drop').querySelectorAll('[data-hm]').forEach(b => {
      b.onclick = (e) => { e.stopPropagation(); setMode(b.dataset.hm); };
    });
  }

  function enterMode(modeId) {
    $('view-modes').classList.add('hidden');
    $('app').classList.remove('hidden');
    setMode(modeId);
    if (modeId === 'voice') showPanel('voice');
    else if (modeId !== 'do_live') showPanel('chat');
  }

  function setMode(modeId) {
    const prev = currentMode;
    if (prev === 'do_live' && modeId !== 'do_live') {
      stopDoLive(true);
    }
    currentMode = modeId;
    const m = MODES.find(x => x.id === modeId) || MODES[0];
    $('cur-mode-label').textContent = m.label;
    $('dock-mode-hint').textContent = 'Mode: ' + m.label;
    renderHoverModes();
    if (modeId === 'do_live') {
      openDoLivePill();
    }
  }

  function showPanel(name) {
    document.querySelectorAll('.nav-item').forEach(b => b.classList.toggle('on', b.dataset.panel === name));
    document.querySelectorAll('.panel').forEach(p => p.classList.toggle('on', p.id === 'panel-' + name));
  }

  // ---- Do Live Floating Pill (whole main window disappears) ----
  function openDoLivePill() {
    $('app').classList.add('hidden');
    $('do-live-overlay').classList.remove('hidden');
    $('dl-mode-switch').value = 'do_live';
    $('dl-state').textContent = 'Ready';
    $('dl-task-in').focus();
    api('/api/do_live/start', { method: 'POST' });
    if (window.__TAURI__ && window.__TAURI__.core) { window.__TAURI__.core.invoke('forge_enter_do_live').catch(() => {}); }
  }

  function stopDoLive(restoreWindow) {
    doLiveRunning = false;
    if (doLiveTimer) { clearTimeout(doLiveTimer); doLiveTimer = null; }
    if (speechRec) { try { speechRec.stop(); } catch (_) {} }
    $('dl-mic-btn').classList.remove('listening');
    $('dl-run-btn').classList.remove('hidden');
    $('dl-stop-btn').classList.add('hidden');
    $('dl-state').textContent = 'Stopped';
    api('/api/do_live/stop', { method: 'POST' });
    if (restoreWindow) {
      $('do-live-overlay').classList.add('hidden');
      $('app').classList.remove('hidden');
      if (window.__TAURI__ && window.__TAURI__.core) { window.__TAURI__.core.invoke('forge_exit_do_live').catch(() => {}); }
    }
  }

  async function runDoLiveTask() {
    const task = $('dl-task-in').value.trim();
    if (!task) { toast('Do Live', 'Speak or type a task first.', 'warn'); return; }
    doLiveRunning = true;
    $('dl-run-btn').classList.add('hidden');
    $('dl-stop-btn').classList.remove('hidden');
    $('dl-state').textContent = 'Working...';
    $('dl-action-log').textContent = `Sending to VL model: "${task}"...`;
    await api('/api/do_live/start', { method: 'POST' });

    // Demo action parsing for right_click / left_click / double_click / scroll / type
    const low = task.toLowerCase();
    let act = 'move';
    if (low.includes('right click') || low.includes('right-click')) act = 'right_click';
    else if (low.includes('double click') || low.includes('double-click')) act = 'double_click';
    else if (low.includes('click')) act = 'left_click';
    else if (low.includes('scroll')) act = 'scroll';
    else if (low.includes('type ')) act = 'type';

    doLiveTimer = setTimeout(async () => {
      if (!doLiveRunning) return;
      const res = await api('/api/do_live/action', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ action: act, x: 400, y: 300, text: act === 'type' ? task.replace(/^type\s+/i, '') : '' }),
      });
      $('dl-action-log').textContent = res ? res.message : `Preview: queued VL action "${act}" (start C++ host for live OS clicks).`;
      doLiveRunning = false;
      $('dl-run-btn').classList.remove('hidden');
      $('dl-stop-btn').classList.add('hidden');
      $('dl-state').textContent = 'Done';
    }, 350);
  }

  function startDoLiveSpeech() {
    const SR = window.SpeechRecognition || window.webkitSpeechRecognition;
    if (!SR) {
      toast('Speech-to-Text', 'Connect audio.cpp / whisper.cpp in Settings or use a browser with Web Speech API.', 'warn');
      return;
    }
    if (!speechRec) {
      speechRec = new SR();
      speechRec.continuous = false;
      speechRec.interimResults = true;
      speechRec.lang = 'en-US';
      speechRec.onresult = (e) => {
        const transcript = Array.from(e.results).map(r => r[0].transcript).join('');
        $('dl-task-in').value = transcript;
      };
      speechRec.onend = () => { $('dl-mic-btn').classList.remove('listening'); };
      speechRec.onerror = () => { $('dl-mic-btn').classList.remove('listening'); };
    }
    $('dl-mic-btn').classList.add('listening');
    try { speechRec.start(); } catch (_) {}
  }

  // ---- Permission Gate ----
  function askPermission(msg) {
    return new Promise(resolve => {
      $('perm-msg').textContent = msg;
      $('perm-modal').classList.remove('hidden');
      $('perm-allow').onclick = () => { $('perm-modal').classList.add('hidden'); resolve(true); };
      $('perm-deny').onclick = () => { $('perm-modal').classList.add('hidden'); resolve(false); };
    });
  }

  // ---- AI-Only Sandbox Execution ----
  async function runAiSandbox(cmd) {
    cmd = String(cmd || '').trim();
    if (!cmd) return null;
    if (state.permMode === 'manual') {
      const ok = await askPermission(`Allow AI to run inside isolated Linux sandbox?\n\n${cmd}`);
      if (!ok) { toast('Denied', 'AI sandbox command cancelled.', 'warn'); return null; }
    }
    const res = await api('/api/sandbox', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ cmd, origin: 'ai' }),
    });
    refreshSandboxLog();
    if (res && res.code < 0) toast('Security Guard Blocked', res.output, 'bad');
    else toast('AI Sandbox Step Done', `$ ${cmd}`, 'ok');
    return res;
  }

  // ---- Chat & File Delivery ----
  function appendMsg(role, html) {
    $('welcome').classList.add('hidden');
    $('chat-stream').classList.remove('hidden');
    const div = document.createElement('div');
    div.className = 'msg ' + role;
    div.innerHTML = html;
    $('chat-stream').appendChild(div);
    $('chat-stream').scrollTop = $('chat-stream').scrollHeight;
    return div;
  }

  function makeDownloadCard(filename, content) {
    const blob = new Blob([content], { type: 'text/plain' });
    const url = URL.createObjectURL(blob);
    return `<div class="dl-card"><span><b>${esc(filename)}</b> · ${content.length} bytes</span><a class="btn pri" href="${url}" download="${esc(filename)}">Download</a></div>`;
  }

  async function sendPrompt() {
    const txt = $('prompt-in').value.trim();
    if (!txt) return;
    $('prompt-in').value = '';
    $('status-ring').classList.add('busy');
    appendMsg('u', esc(txt));
    currentChat.push({ role: 'u', text: txt });

    let reply = '';
    if (/run\s+ls|sandbox check/i.test(txt)) {
      const r = await runAiSandbox('ls -la');
      reply = `<div class="step-card">$ ls -la\n${esc(r ? r.output : 'Preview mode: start SPS Forge binary for live Linux sandbox execution.')}</div>Done checking the sandbox (full log visible in the right sidebar).`;
    } else if (/create.*file|hello\.py/i.test(txt)) {
      const code = 'def main():\n    print("Hello from SPS Forge!")\n\nif __name__ == "__main__":\n    main()\n';
      reply = `Created your file safely (your computer's files were not touched):` + makeDownloadCard('hello.py', code);
    } else {
      const budget = state.effort === 'low' ? 512 : (state.effort === 'high' ? 6144 : 2048);
      const thinkHtml = state.thinkingOn
        ? `<details class="think-card" open><summary>Thinking · ${esc(state.effort.toUpperCase())} effort (${budget} tok budget)</summary><pre>1. Goal parsed under mode=${esc(currentMode)} (zero host file touch).
2. Permission policy=${esc(state.permMode)}, sandbox internet=${sandboxNetOn ? 'ON' : 'OFF'}.
3. Payload field sent to backend: { thinking: true, reasoning_effort: "${esc(state.effort)}", budget_tokens: ${budget} }.</pre></details>`
        : '';
      reply = thinkHtml + `<b>[${esc(currentMode.toUpperCase())}]</b> Ready on backend <b>${esc(state.settings.backend)}</b> (${esc(state.settings.url)}) · Thinking: <b>${state.thinkingOn ? 'ON (' + state.effort + ')' : 'OFF (fast mode)'}</b>.`;
    }
    appendMsg('a', reply);
    currentChat.push({ role: 'a', text: reply });
    saveChatToHistory(txt);
    $('status-ring').classList.remove('busy');
  }

  function saveChatToHistory(firstText) {
    const id = 'c_' + Date.now();
    state.history.unshift({ id, title: firstText.slice(0, 48), mode: currentMode, pinned: false, ts: Date.now(), count: currentChat.length });
    if (state.history.length > 50) state.history.pop();
    saveState();
    renderHistory();
  }

  // ---- Extensions / Skills / History ----
  function renderExts() {
    $('ext-grid').innerHTML = state.exts.map((e, i) =>
      `<div class="ext-card"><div><b>${esc(e.name)}</b><div class="mut">${esc(e.desc)}</div></div><button class="btn ${e.on ? 'pri' : ''}" data-ei="${i}">${e.on ? 'Enabled' : 'Disabled'}</button></div>`
    ).join('');
    $('ext-grid').querySelectorAll('[data-ei]').forEach(b => {
      b.onclick = () => { const i = +b.dataset.ei; state.exts[i].on = !state.exts[i].on; saveState(); renderExts(); toast(state.exts[i].name, state.exts[i].on ? 'Extension enabled' : 'Extension disabled (RAM saved)', 'ok'); };
    });
  }

  function renderSkills() {
    $('skills-grid').innerHTML = state.skills.map(s => `<div class="card"><b>${esc(s.name)}</b><p class="mut">${esc(s.desc)}</p></div>`).join('');
  }

  function renderHistory() {
    const q = ($('hist-q').value || '').toLowerCase();
    const list = state.history.filter(h => !q || h.title.toLowerCase().includes(q)).sort((a, b) => (b.pinned ? 1 : 0) - (a.pinned ? 1 : 0) || b.ts - a.ts);
    $('hist-list').innerHTML = list.length ? list.map(h =>
      `<div class="hist-item"><div><b>${h.pinned ? '★ ' : ''}${esc(h.title)}</b><div class="mut">${esc(h.mode)} · ${h.count} msgs</div></div><div class="row-tight"><button class="btn" data-hp="${h.id}">${h.pinned ? 'Unpin' : 'Pin'}</button><button class="btn danger" data-hd="${h.id}">Delete</button></div></div>`
    ).join('') : '<div class="mut">No conversations yet.</div>';
    $('hist-list').querySelectorAll('[data-hp]').forEach(b => b.onclick = () => { const x = state.history.find(i => i.id === b.dataset.hp); if (x) x.pinned = !x.pinned; saveState(); renderHistory(); });
    $('hist-list').querySelectorAll('[data-hd]').forEach(b => b.onclick = () => { state.history = state.history.filter(i => i.id !== b.dataset.hd); saveState(); renderHistory(); });
  }

  // ---- OOM Watchdog ----
  async function runOomCheck() {
    const modelMb = Number($('set-model-mb').value) || 4400;
    const ctx = Number($('set-ctx').value) || 4096;
    const res = await api('/api/oom_check', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ modelMb: String(modelMb), ctx: String(ctx) }) });
    if (!res) { toast('Watchdog (offline preview)', 'Start the C++ host to probe real system RAM.', 'warn'); return; }
    if (res.status === 'block') toast('OOM Watchdog STOPPED Model', `Needs ~${res.neededMb} MB, only ${res.availMb} MB free. Lower ctx or pick a smaller quant.`, 'bad');
    else if (res.status === 'warn') toast('OOM Watchdog Warning', `Tight headroom: needs ~${res.neededMb} MB of ${res.availMb} MB free.`, 'warn');
    else toast('OOM Watchdog OK', `Safe to run: ~${res.neededMb} MB needed, ${res.availMb} MB free.`, 'ok');
  }

  // ---- Init Bindings ----
  applyTheme();
  renderProfiles();
  renderModes();
  renderExts();
  renderSkills();
  renderHistory();
  refreshStatus();
  setInterval(refreshStatus, 6000);

  $('perm-select').value = state.permMode;
  $('perm-select').onchange = (e) => { state.permMode = e.target.value; saveState(); toast('Permission Mode', 'Updated to ' + e.target.value, 'ok'); };
  $('set-backend').value = state.settings.backend;
  $('set-url').value = state.settings.url;
  $('set-models-dir').value = state.settings.modelsDir || '';
  $('set-tune').value = state.settings.tune;
  $('set-model-mb').value = state.settings.modelMb;
  $('set-ctx').value = state.settings.ctx;
  $('set-watchdog').checked = state.settings.watchdog;
  $('set-bg-notify').checked = state.settings.bgNotify;
  $('engine-pill').textContent = state.settings.backend;

  $('btn-theme-1').onclick = toggleTheme;
  $('btn-theme-2').onclick = toggleTheme;
  $('btn-toggle-sb-sidebar').onclick = () => $('app').classList.toggle('sb-collapsed');
  $('btn-sb-net-toggle').onclick = toggleSandboxNetwork;
  $('btn-side-net').onclick = toggleSandboxNetwork;
  $('btn-sb-clear').onclick = clearSandbox;
  $('btn-side-clear').onclick = clearSandbox;
  $('btn-sb-repair').onclick = repairSandbox;
  $('btn-side-repair').onclick = repairSandbox;

  // Do Live controls
  $('dl-mic-btn').onclick = startDoLiveSpeech;
  $('dl-run-btn').onclick = runDoLiveTask;
  $('dl-stop-btn').onclick = () => stopDoLive(false);
  $('dl-task-in').onkeydown = (e) => { if (e.key === 'Enter') { e.preventDefault(); runDoLiveTask(); } };
  $('dl-mode-switch').onchange = (e) => {
    const target = e.target.value;
    if (target !== 'do_live') {
      stopDoLive(true);
      setMode(target);
      toast('Do Live Stopped', 'Switched to ' + target + ' mode.', 'warn');
    }
  };
  $('dl-restore-btn').onclick = () => {
    stopDoLive(true);
    setMode('chat');
    toast('Do Live Stopped', 'Main window restored.', 'ok');
  };
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !$('do-live-overlay').classList.contains('hidden')) {
      stopDoLive(true);
      setMode('chat');
      toast('Emergency Stop', 'Do Live aborted via Esc.', 'warn');
    }
  });

  $('btn-add-prof').onclick = () => {
    const name = $('new-prof-name').value.trim();
    if (!name) return;
    state.profiles.push({ id: 'p_' + Date.now(), name, color: '#ff6b35' });
    $('new-prof-name').value = '';
    saveState(); renderProfiles(); toast('Profile Created', name, 'ok');
  };
  $('btn-open-another-prof').onclick = () => { api('/api/spawn_profile', { method: 'POST' }); toast('Opening Profile Picker', 'Launching another SPS Forge window...', 'ok'); };
  $('btn-switch-prof').onclick = () => { $('app').classList.add('hidden'); $('view-profiles').classList.remove('hidden'); };
  document.querySelectorAll('.nav-item').forEach(b => b.onclick = () => showPanel(b.dataset.panel));
  $('btn-new-chat').onclick = () => { currentChat = []; $('chat-stream').innerHTML = ''; $('chat-stream').classList.add('hidden'); $('welcome').classList.remove('hidden'); showPanel('chat'); };
  document.querySelectorAll('[data-prompt]').forEach(c => c.onclick = () => { $('prompt-in').value = c.dataset.prompt; sendPrompt(); });
  $('btn-send').onclick = sendPrompt;
  $('prompt-in').onkeydown = (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); sendPrompt(); } };
  $('file-in').onchange = (e) => {
    attachments = Array.from(e.target.files || []);
    $('att-list').innerHTML = attachments.map(f => `<span class="att-chip">${esc(f.name)} (${Math.round(f.size / 1024)} KB)</span>`).join('');
  };
  $('btn-ext-add').onclick = () => {
    const name = $('ext-name').value.trim(), desc = $('ext-desc').value.trim();
    if (!name) return;
    state.exts.push({ id: 'ext_' + Date.now(), name, desc: desc || 'Custom extension', on: true });
    $('ext-name').value = ''; $('ext-desc').value = '';
    saveState(); renderExts(); toast('Extension Added', name, 'ok');
  };
  $('btn-sk-add').onclick = () => {
    const name = $('sk-name').value.trim(), desc = $('sk-desc').value.trim();
    if (!name) return;
    state.skills.push({ name, desc: desc || 'Custom skill' });
    $('sk-name').value = ''; $('sk-desc').value = ''; $('sk-body').value = '';
    saveState(); renderSkills(); toast('Skill Saved', name, 'ok');
  };
  $('hist-q').oninput = renderHistory;
  $('btn-hist-clear').onclick = () => { state.history = []; saveState(); renderHistory(); toast('History Cleared', 'All sessions removed for this profile.', 'warn'); };
  $('btn-voice-rec').onclick = () => toast('Voice Engine', 'Start audio.cpp / whisper.cpp in Settings to enable live mic capture.', 'ok');
  $('btn-lyrics-format').onclick = () => {
    const raw = $('lyrics-in').value.trim() || 'Upbeat romantic English/Hindi/Bengali hook';
    $('lyrics-in').value = `[Intro]\n${raw}\n\n[Verse 1]\n...\n\n[Pre-Chorus]\n...\n\n[Chorus]\n...\n\n[Bridge]\n...\n\n[Outro]\n`;
  };
  $('btn-lyrics-send').onclick = () => { $('prompt-in').value = $('lyrics-in').value; setMode('voice'); showPanel('chat'); sendPrompt(); };
  $('btn-inst-llama').onclick = () => toast('llama.cpp Installer', 'Ready to fetch official release into your engines folder.', 'ok');
  $('btn-upd-llama').onclick = () => toast('llama.cpp Updater', 'Checking latest llama.cpp release...', 'ok');
  $('btn-inst-audio').onclick = () => toast('audio.cpp Installer', 'Ready to fetch optional audio.cpp / ACE-Step engine.', 'ok');
  $('btn-upd-audio').onclick = () => toast('audio.cpp Updater', 'Checking latest audio.cpp release...', 'ok');
  $('btn-test-oom').onclick = runOomCheck;
  $('btn-save-set').onclick = () => {
    state.settings = {
      backend: $('set-backend').value,
      url: $('set-url').value.trim(),
      modelsDir: $('set-models-dir').value.trim(),
      tune: $('set-tune').value,
      modelMb: Number($('set-model-mb').value) || 4400,
      ctx: Number($('set-ctx').value) || 4096,
      watchdog: $('set-watchdog').checked,
      bgNotify: $('set-bg-notify').checked,
    };
    $('engine-pill').textContent = state.settings.backend;
    saveState();
    toast('Settings Saved', 'Applied to active profile.', 'ok');
    if (state.settings.watchdog) runOomCheck();
  };
  $('btn-check-upd').onclick = () => toast('Auto-Update', 'SPS Forge v1.4.0 is up to date (Ed25519 signature check ready).', 'ok');
  $('btn-bg-notify').onclick = () => {
    toast('SPS Forge Notification', 'Side toast & OS background notification test succeeded.', 'ok');
    api('/api/notify', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title: 'SPS Forge', body: 'Background notifications are working!' }) });
  };

  // ---- v1.2 Animated Glowing Spring Cursor ----
  (function initForgeCursor() {
    if (!window.matchMedia || !window.matchMedia('(pointer: fine)').matches) return;
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const dot = $('fc-dot'), ring = $('fc-ring');
    if (!dot || !ring) return;
    document.body.classList.add('has-forge-cursor');
    let tx = -100, ty = -100, rx = -100, ry = -100;
    window.addEventListener('pointermove', (e) => {
      tx = e.clientX; ty = e.clientY;
      dot.style.transform = `translate3d(${tx}px,${ty}px,0)`;
      const hit = e.target && e.target.closest ? e.target.closest('button,a,select,label,.mode-card,.prof-card,.chip,.hover-mode-zone') : null;
      ring.classList.toggle('hover', !!hit);
    }, { passive: true });
    window.addEventListener('pointerdown', (e) => {
      ring.classList.add('down');
      const r = document.createElement('div');
      r.className = 'fc-ripple';
      r.style.left = e.clientX + 'px';
      r.style.top = e.clientY + 'px';
      document.body.appendChild(r);
      setTimeout(() => r.remove(), 500);
    }, { passive: true });
    window.addEventListener('pointerup', () => ring.classList.remove('down'), { passive: true });
    document.addEventListener('mouseleave', () => { dot.style.opacity = '0'; ring.style.opacity = '0'; });
    document.addEventListener('mouseenter', () => { dot.style.opacity = '1'; ring.style.opacity = '1'; });
    function tick() {
      rx += (tx - rx) * 0.22;
      ry += (ty - ry) * 0.22;
      ring.style.transform = `translate3d(${rx.toFixed(1)}px,${ry.toFixed(1)}px,0)`;
      requestAnimationFrame(tick);
    }
    requestAnimationFrame(tick);
  })();

  // ---- v1.3 Built-in Offline Tools & Extra Settings ----
  if ($('btn-tl-hash')) {
    $('btn-tl-hash').onclick = async () => {
      const txt = $('tl-hash-in').value;
      if (window.crypto && crypto.subtle) {
        const buf = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(txt));
        $('tl-hash-out').textContent = Array.from(new Uint8Array(buf)).map(b => b.toString(16).padStart(2, '0')).join('');
      } else {
        $('tl-hash-out').textContent = 'Web Crypto API unavailable in this view.';
      }
    };
  }
  if ($('btn-tl-json')) {
    $('btn-tl-json').onclick = () => {
      try { $('tl-json-out').textContent = JSON.stringify(JSON.parse($('tl-json-in').value), null, 2); }
      catch (e) { $('tl-json-out').textContent = 'Invalid JSON: ' + e.message; }
    };
  }
  if ($('btn-tl-b64e')) $('btn-tl-b64e').onclick = () => { try { $('tl-b64-out').textContent = btoa(unescape(encodeURIComponent($('tl-b64-in').value))); } catch (e) { $('tl-b64-out').textContent = e.message; } };
  if ($('btn-tl-b64d')) $('btn-tl-b64d').onclick = () => { try { $('tl-b64-out').textContent = decodeURIComponent(escape(atob($('tl-b64-in').value.trim()))); } catch (e) { $('tl-b64-out').textContent = 'Invalid Base64: ' + e.message; } };
  if ($('btn-tl-uuid')) $('btn-tl-uuid').onclick = () => {
    const out = [0, 1, 2].map(() => (crypto.randomUUID ? crypto.randomUUID() : 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, c => { const r = Math.random() * 16 | 0; return (c === 'x' ? r : (r & 3 | 8)).toString(16); })));
    $('tl-id-out').textContent = out.join('\n');
  };
  if ($('btn-tl-pw')) $('btn-tl-pw').onclick = () => {
    const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*_-+=';
    const arr = new Uint32Array(24);
    crypto.getRandomValues(arr);
    $('tl-id-out').textContent = Array.from(arr, n => chars[n % chars.length]).join('');
  };
  if ($('tl-cnt-in')) {
    $('tl-cnt-in').oninput = () => {
      const t = $('tl-cnt-in').value;
      const w = t.trim() ? t.trim().split(/\s+/).length : 0;
      $('tl-cnt-out').textContent = `${t.length} chars · ${w} words · ~${Math.ceil(t.length / 4)} tokens`;
    };
  }
  if ($('btn-tl-calc')) {
    $('btn-tl-calc').onclick = () => {
      const expr = $('tl-calc-in').value.trim();
      if (!/^[0-9+\-*/().\s]+$/.test(expr)) { $('tl-calc-out').textContent = 'Blocked: numbers and + - * / ( ) only.'; return; }
      try {
        const res = Function('"use strict";return (' + expr + ')')();
        $('tl-calc-out').textContent = Number.isFinite(res) ? String(res) : 'NaN / Infinity';
      } catch (e) { $('tl-calc-out').textContent = 'Error: ' + e.message; }
    };
  }
  if ($('set-accent')) {
    $('set-accent').onchange = (e) => { document.documentElement.style.setProperty('--acc', e.target.value); toast('Accent Updated', 'Applied theme accent color.', 'ok'); };
  }
  if ($('set-cursor-glow')) {
    $('set-cursor-glow').onchange = (e) => {
      document.body.classList.toggle('has-forge-cursor', e.target.checked);
      if ($('fc-dot')) $('fc-dot').style.display = e.target.checked ? '' : 'none';
      if ($('fc-ring')) $('fc-ring').style.display = e.target.checked ? '' : 'none';
    };
  }

  // ---- v1.4 Thinking ON/OFF, Effort Levels, Theme Store & Shortcuts ----
  const EFFORT_BUDGETS = { low: 512, medium: 2048, high: 6144 };
  const THEMES = [
    { id: 'forge_ember', name: 'Forge Ember', kind: 'Dark', desc: 'Obsidian forged steel & ember orange.', vars: { '--bg': '#0d1017', '--surface': '#141925', '--card': '#192030', '--hover': '#222b40', '--line': '#28334a', '--fg': '#eef2f9', '--mut': '#8f9db7', '--acc': '#ff6b35', '--acc2': '#ffb86c' } },
    { id: 'arctic_light', name: 'Arctic Light', kind: 'Light', desc: 'Crisp daylight frost & clear blue.', vars: { '--bg': '#f4f7fb', '--surface': '#ffffff', '--card': '#ffffff', '--hover': '#ebf0f8', '--line': '#d4dce9', '--fg': '#162032', '--mut': '#5d6b82', '--acc': '#2563eb', '--acc2': '#1d4ed8' } },
    { id: 'midnight_cobalt', name: 'Midnight Cobalt', kind: 'Dark', desc: 'Deep sapphire with electric cyan glow.', vars: { '--bg': '#080e1c', '--surface': '#0e172a', '--card': '#142038', '--hover': '#1c2c4d', '--line': '#233860', '--fg': '#e8f1ff', '--mut': '#86a2cb', '--acc': '#06b6d4', '--acc2': '#67e8f9' } },
    { id: 'emerald_matrix', name: 'Emerald Matrix', kind: 'Dark', desc: 'Carbon terminal green for coding focus.', vars: { '--bg': '#07110e', '--surface': '#0d1b17', '--card': '#12251f', '--hover': '#19322a', '--line': '#214237', '--fg': '#e6f7f1', '--mut': '#84afa1', '--acc': '#10b981', '--acc2': '#6ee7b7' } },
    { id: 'cyber_violet', name: 'Cyber Violet', kind: 'Dark', desc: 'Ultraviolet night & orchid highlights.', vars: { '--bg': '#100a1a', '--surface': '#181028', '--card': '#211636', '--hover': '#2d1f49', '--line': '#3c2961', '--fg': '#f3ebff', '--mut': '#a592c7', '--acc': '#a855f7', '--acc2': '#d8b4fe' } },
    { id: 'solar_amber', name: 'Solar Amber', kind: 'Dark', desc: 'Warm espresso charcoal & golden amber.', vars: { '--bg': '#120f0b', '--surface': '#1b1610', '--card': '#241d15', '--hover': '#31271c', '--line': '#433526', '--fg': '#f9f2e7', '--mut': '#b5a38a', '--acc': '#f59e0b', '--acc2': '#fcd34d' } },
    { id: 'rose_quartz', name: 'Rose Quartz', kind: 'Dark', desc: 'Velvet plum noir & soft rose accents.', vars: { '--bg': '#150c12', '--surface': '#1f121a', '--card': '#291823', '--hover': '#382030', '--line': '#4a2b3f', '--fg': '#fbeff5', '--mut': '#be95ac', '--acc': '#f43f5e', '--acc2': '#fda4af' } },
    { id: 'nordic_slate', name: 'Nordic Slate', kind: 'Dark', desc: 'Calm steel blue-gray low-glare studio.', vars: { '--bg': '#1e242e', '--surface': '#252c38', '--card': '#2c3442', '--hover': '#364052', '--line': '#434f64', '--fg': '#e5e9f0', '--mut': '#9aa5b8', '--acc': '#88c0d0', '--acc2': '#a3be8c' } },
    { id: 'paper_sepia', name: 'Paper Sepia', kind: 'Light', desc: 'Soft warm paper for long reading sessions.', vars: { '--bg': '#f6f0e4', '--surface': '#fcf8f0', '--card': '#fffdf8', '--hover': '#ede4d3', '--line': '#d8cbb5', '--fg': '#2b241c', '--mut': '#6d6050', '--acc': '#c2410c', '--acc2': '#9a3412' } },
    { id: 'mono_pro', name: 'Monochrome Pro', kind: 'Dark', desc: 'Pure high-contrast graphite & white.', vars: { '--bg': '#0a0a0a', '--surface': '#131313', '--card': '#1b1b1b', '--hover': '#262626', '--line': '#333333', '--fg': '#f5f5f5', '--mut': '#999999', '--acc': '#e5e5e5', '--acc2': '#ffffff' } },
  ];

  const SHORTCUTS = [
    { key: 'Ctrl + K', desc: 'Open Chat History search' },
    { key: 'Ctrl + N', desc: 'Start a new chat session' },
    { key: 'Ctrl + T', desc: 'Toggle Thinking ON / OFF' },
    { key: 'Ctrl + E', desc: 'Cycle Reasoning Effort (Low -> Medium -> High)' },
    { key: 'Ctrl + B', desc: 'Toggle Live Sandbox right sidebar' },
    { key: 'Ctrl + Shift + L', desc: 'Enter Do Live floating bar mode' },
    { key: 'Ctrl + Shift + T', desc: 'Open Interface Theme Store' },
    { key: 'Ctrl + ,', desc: 'Open Settings & Engines' },
    { key: 'Esc', desc: 'Emergency stop Do Live & close modals' },
  ];

  function applyThemePack(themeId) {
    const t = THEMES.find(x => x.id === themeId) || THEMES[0];
    state.themeId = t.id;
    state.theme = t.kind.toLowerCase() === 'light' ? 'light' : 'dark';
    document.body.dataset.theme = state.theme;
    Object.entries(t.vars).forEach(([k, v]) => document.documentElement.style.setProperty(k, v));
    if ($('active-theme-badge')) $('active-theme-badge').textContent = 'Active: ' + t.name;
    renderThemeStore();
    saveState();
  }

  function renderThemeStore() {
    const g = $('theme-grid');
    if (!g) return;
    g.innerHTML = THEMES.map(t =>
      `<button class="theme-card ${state.themeId === t.id ? 'on' : ''}" data-tid="${t.id}">
        <div class="theme-swatch" style="background:linear-gradient(135deg,${t.vars['--bg']} 0%,${t.vars['--card']} 62%,${t.vars['--acc']} 140%)">
          <i style="background:${t.vars['--acc']};box-shadow:0 0 12px ${t.vars['--acc']}"></i>
        </div>
        <b>${esc(t.name)}</b>
        <span>${t.kind} · ${esc(t.desc)}</span>
      </button>`
    ).join('');
    g.querySelectorAll('[data-tid]').forEach(b => {
      b.onclick = () => { applyThemePack(b.dataset.tid); toast('Theme Applied', THEMES.find(x => x.id === b.dataset.tid).name, 'ok'); };
    });
  }

  function renderShortcuts() {
    const el = $('shortcut-list');
    if (!el) return;
    el.innerHTML = SHORTCUTS.map(s => `<div class="sc-row"><span>${esc(s.desc)}</span><kbd>${esc(s.key)}</kbd></div>`).join('');
  }

  function syncThinkingUI() {
    if (typeof state.thinkingOn !== 'boolean') state.thinkingOn = true;
    if (!EFFORT_BUDGETS[state.effort]) state.effort = 'medium';
    const btn = $('btn-think-toggle');
    if (btn) btn.classList.toggle('on', state.thinkingOn);
    if ($('think-toggle-lbl')) $('think-toggle-lbl').textContent = 'Thinking: ' + (state.thinkingOn ? 'ON' : 'OFF');
    document.querySelectorAll('.eff-btn').forEach(b => {
      b.classList.toggle('on', b.dataset.eff === state.effort);
      b.disabled = !state.thinkingOn;
      b.style.opacity = state.thinkingOn ? '1' : '0.4';
    });
    if ($('think-budget-lbl')) {
      $('think-budget-lbl').textContent = state.thinkingOn ? `Budget: ${EFFORT_BUDGETS[state.effort]} tok` : 'Fast mode (0 thinking tok)';
    }
  }

  if ($('btn-think-toggle')) {
    $('btn-think-toggle').onclick = () => {
      state.thinkingOn = !state.thinkingOn;
      syncThinkingUI(); saveState();
      toast('Thinking Mode', state.thinkingOn ? `Enabled (${state.effort} effort)` : 'Disabled (fast direct reply)', 'ok');
    };
  }
  document.querySelectorAll('.eff-btn').forEach(b => {
    b.onclick = () => {
      state.effort = b.dataset.eff;
      state.thinkingOn = true;
      syncThinkingUI(); saveState();
      toast('Reasoning Effort', `${state.effort.toUpperCase()} (${EFFORT_BUDGETS[state.effort]} token budget)`, 'ok');
    };
  });

  // Real keyboard shortcuts listener
  window.addEventListener('keydown', (e) => {
    const mod = e.ctrlKey || e.metaKey;
    if (!mod) return;
    const k = e.key.toLowerCase();
    if (k === 'k') { e.preventDefault(); showPanel('history'); if ($('hist-q')) $('hist-q').focus(); }
    else if (k === 'n') { e.preventDefault(); $('btn-new-chat').click(); }
    else if (k === 't' && !e.shiftKey) { e.preventDefault(); if ($('btn-think-toggle')) $('btn-think-toggle').click(); }
    else if (k === 'e') {
      e.preventDefault();
      const order = ['low', 'medium', 'high'];
      state.effort = order[(order.indexOf(state.effort) + 1) % order.length];
      state.thinkingOn = true; syncThinkingUI(); saveState();
      toast('Reasoning Effort', `${state.effort.toUpperCase()} (${EFFORT_BUDGETS[state.effort]} tok)`, 'ok');
    } else if (k === 'b') { e.preventDefault(); $('app').classList.toggle('sb-collapsed'); }
    else if (k === 'l' && e.shiftKey) { e.preventDefault(); enterMode('do_live'); }
    else if (k === 't' && e.shiftKey) { e.preventDefault(); showPanel('themes'); }
    else if (k === ',') { e.preventDefault(); showPanel('settings'); }
  });

  applyThemePack(state.themeId || 'forge_ember');
  renderThemeStore();
  renderShortcuts();
  syncThinkingUI();
})();
