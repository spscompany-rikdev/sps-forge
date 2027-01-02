// SPS Forge v3.0 — Claude-style Off-White Local AI Studio
// Pure ES6. Works seamlessly with the C++20 loopback API (/api/*) AND standalone preview mode.
(() => {
  const $ = (id) => document.getElementById(id);
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  let sandboxNetOn = false;
  let history = [];
  let previewFiles = {
    'notes.md': '# SPS Forge Sandbox\n\nTODO: Run tests inside sandbox\nAll AI edits stay strictly inside this isolated folder.\n',
    'app.py': 'def greet(name):\n    return f"Hello from SPS Forge, {name}!"\n\nif __name__ == "__main__":\n    print(greet("Sandbox"))\n'
  };
  let dlTimer = null;
  let dlRunning = false;
  let currentLyrics = '';
  let currentSongTitle = 'sps_forge_song';
  let currentLangCode = 'en';

  const SKILLS = [
    { name: 'coder', desc: 'Safe code edits, refactoring, and tests inside the isolated sandbox.' },
    { name: 'security_audit', desc: 'Audits commands, paths, and updates against Rust + Zig sandbox guards.' },
    { name: 'voice_lyrics', desc: 'Auto-language lyrics (EN/HI/BN/ES/FR/JA/KO/AR) tuned for 16 GB RAM CPU.' },
    { name: 'desktop_automation', desc: 'Skydive-style Do Live cursor control with left/right/double click and stop pill.' },
    { name: 'data_analyst', desc: 'Chunked reading and analysis of large files (1 GB+ safe) inside sandbox.' },
    { name: 'prompt_architect', desc: 'Structures clear, grounded prompts and plans before running commands.' },
  ];

  // ---- Toasts ----
  function toast(title, body, kind = '') {
    const wrap = $('toasts');
    if (!wrap) return;
    const el = document.createElement('div');
    el.className = 'toast ' + kind;
    el.innerHTML = `<strong>${esc(title)}</strong><div class="mut" style="margin-top:2px;">${esc(body)}</div>`;
    wrap.appendChild(el);
    setTimeout(() => { el.style.opacity = '0'; setTimeout(() => el.remove(), 220); }, 3600);
  }

  // ---- API helper (graceful fallback when running without C++ backend) ----
  async function api(path, opts) {
    try {
      const r = await fetch(path, opts);
      if (!r.ok) return { ok: false, status: r.status, preview: false };
      return await r.json();
    } catch {
      return null;
    }
  }

  // ---- Theme & Layout ----
  function applyTheme(t) {
    document.body.dataset.theme = t;
    localStorage.setItem('sps_forge_theme', t);
  }
  applyTheme(localStorage.getItem('sps_forge_theme') || 'light');
  $('btn-theme-toggle').addEventListener('click', () => {
    applyTheme(document.body.dataset.theme === 'dark' ? 'light' : 'dark');
  });

  const shell = $('app-shell');
  $('btn-toggle-left').addEventListener('click', () => shell.classList.toggle('left-collapsed'));
  $('btn-toggle-right').addEventListener('click', () => shell.classList.toggle('right-collapsed'));

  // ---- Navigation ----
  const titles = {
    chat: 'Chat & Agent',
    dolive: 'Do Live (Skydive)',
    voice: 'Voice & Lyrics Studio',
    tools: 'Sandbox Tools & Big Files',
    skills: 'Skills & Rules',
    settings: 'Settings & RAM',
  };
  function showView(name) {
    document.querySelectorAll('.view').forEach((v) => v.classList.toggle('active', v.id === 'view-' + name));
    document.querySelectorAll('.nav-item').forEach((b) => b.classList.toggle('active', b.dataset.view === name));
    $('topbar-title').textContent = titles[name] || 'SPS Forge';
    if (name === 'dolive') $('do-live-pill').classList.add('hidden');
  }
  document.querySelectorAll('.nav-item').forEach((btn) => btn.addEventListener('click', () => showView(btn.dataset.view)));

  document.querySelectorAll('.rtab').forEach((tab) => {
    tab.addEventListener('click', () => {
      const key = tab.dataset.rtab;
      document.querySelectorAll('.rtab').forEach((t) => t.classList.toggle('active', t === tab));
      document.querySelectorAll('.rpane').forEach((p) => p.classList.toggle('active', p.id === 'rpane-' + key));
      if (key === 'files') refreshFiles();
      if (key === 'logs') refreshLogs();
    });
  });

  // ---- Status & Sandbox Network ----
  function syncNetUI(on) {
    sandboxNetOn = !!on;
    $('sb-net-pill').textContent = sandboxNetOn ? 'Internet: ON' : 'Internet: OFF';
    $('sb-net-pill').className = 'pill ' + (sandboxNetOn ? 'warn' : '');
    $('btn-composer-net').textContent = sandboxNetOn ? 'Net: ON' : 'Net: OFF';
  }
  // Low RAM Mode: auto-enabled when free system RAM is low, since this app's whole point is
  // sharing a 16GB CPU-only box with a local LLM — the LLM's RAM need always comes first. When
  // on, this turns off the cosmetic extras that cost real (if individually small) memory/CPU:
  // the Web Audio backing pad (a live AudioContext + oscillators), and the CSS animations on
  // the timeline/pulse/wave elements. Nothing functional is disabled — lyrics still generate,
  // Do Live still runs, playback still speaks each part — only the decorative layer is trimmed.
  let lowRamMode = false;
  const LOW_RAM_THRESHOLD_MB = 3072; // below ~3GB free, assume the LLM needs the headroom more than we do
  function applyLowRamMode(on) {
    lowRamMode = on;
    document.body.classList.toggle('low-ram', on);
  }
  async function refreshStatus() {
    const s = await api('/api/status');
    if (s && s.ok) {
      const av = (s.availMb / 1024).toFixed(1);
      const tot = (s.totalMb / 1024).toFixed(1);
      const lowRam = s.availMb < LOW_RAM_THRESHOLD_MB;
      $('sys-badge').textContent = `${s.os} · ${av}/${tot} GB free · ${s.sandbox}` + (lowRam ? ' · ⚠ Low RAM Mode' : '');
      $('ram-mini').textContent = `${av} GB free RAM` + (lowRam ? ' (Low RAM Mode on)' : '');
      syncNetUI(s.sandboxNet);
      if (lowRam !== lowRamMode) {
        applyLowRamMode(lowRam);
        if (lowRam) toast('Low RAM Mode enabled', 'Free memory is limited, so background animations and the audio pad are paused to leave room for your LLM.', 'warn');
      }
    } else {
      $('sys-badge').textContent = 'v3.0 · Preview mode (no host)';
    }
  }
  async function toggleNet() {
    const next = !sandboxNetOn;
    const res = await api('/api/sandbox/network', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ enabled: next }),
    });
    syncNetUI(res ? res.enabled : next);
    toast('Sandbox Network', next ? 'Internet ENABLED inside sandbox.' : 'Internet DISABLED (air-gapped).', next ? 'warn' : 'ok');
  }
  $('btn-composer-net').addEventListener('click', toggleNet);
  $('btn-set-net').addEventListener('click', toggleNet);

  // ---- Reset / Repair Sandbox (never touches user's OS) ----
  async function resetWholeSandbox() {
    if (!confirm('Reset the entire SPS Forge sandbox folder?\n\nYour computer OS files will NOT be touched.')) return;
    const res = await api('/api/sandbox/clear', { method: 'POST' });
    if (!res) { previewFiles = {}; }
    toast('Sandbox Reset', 'Isolated sandbox wiped cleanly. Your OS files are untouched.', 'ok');
    refreshFiles();
    refreshLogs();
  }
  async function repairSandbox() {
    const res = await api('/api/sandbox/repair', { method: 'POST' });
    syncNetUI(false);
    toast('Sandbox Repaired', res && res.message ? res.message : 'Sandbox reset and internet locked OFF.', 'ok');
    refreshFiles();
    refreshLogs();
  }
  ['btn-tools-clear', 'btn-set-clear', 'btn-files-reset'].forEach((id) => $(id).addEventListener('click', resetWholeSandbox));
  ['btn-tools-repair', 'btn-set-repair'].forEach((id) => $(id).addEventListener('click', repairSandbox));

  // ---- Files & Chunked Big-File Reader ----
  async function refreshFiles() {
    const listEl = $('files-list');
    const res = await api('/api/sandbox/files/list', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ path: '' }),
    });
    const items = res && res.ok
      ? res.items
      : Object.keys(previewFiles).map((k) => ({ name: k, isDir: false, size: previewFiles[k].length }));

    if (!items.length) {
      listEl.innerHTML = '<div class="mut">Sandbox is empty.</div>';
      return;
    }
    listEl.innerHTML = items.map((it) => `
      <div class="file-row" data-fname="${esc(it.name)}" data-isdir="${it.isDir ? '1' : '0'}">
        <span>${it.isDir ? '📁' : '📄'} ${esc(it.name)}</span>
        <span class="mut mono">${it.isDir ? 'dir' : formatBytes(it.size)}</span>
      </div>
    `).join('');
    listEl.querySelectorAll('.file-row').forEach((row) => {
      row.addEventListener('click', () => {
        if (row.dataset.isdir === '1') return;
        readChunk(row.dataset.fname, 0);
      });
    });
  }
  function formatBytes(b) {
    if (b >= 1024 ** 3) return (b / 1024 ** 3).toFixed(2) + ' GB';
    if (b >= 1024 ** 2) return (b / 1024 ** 2).toFixed(1) + ' MB';
    if (b >= 1024) return (b / 1024).toFixed(1) + ' KB';
    return b + ' B';
  }
  async function readChunk(name, offset) {
    const res = await api('/api/sandbox/files/read', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ path: name, offset, limit: 65536 }),
    });
    if (res && res.ok) {
      $('chunk-info').textContent = `${name} · ${formatBytes(res.bytesRead)} / ${formatBytes(res.totalSize)}`;
      $('chunk-view').textContent = res.content;
    } else if (previewFiles[name] !== undefined) {
      $('chunk-info').textContent = `${name} · preview`;
      $('chunk-view').textContent = previewFiles[name];
    }
  }
  $('btn-files-refresh').addEventListener('click', refreshFiles);

  // ---- Sandbox Terminal & Command Runner ----
  async function runSandboxCmd(cmd, origin = 'ai') {
    const res = await api('/api/sandbox', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ cmd, origin }),
    });
    if (res) {
      refreshLogs();
      return res;
    }
    // Safe preview fallback (cosmetic only — the real guard lives server-side in
    // sps_forge_core / forge_guard.zig / cpp host; this just avoids a misleading
    // "success" toast in preview mode when no backend is running).
    const blocked = /rm\s+-rf\s+(\/|~|\*)|rm\s+-fr\s+|sudo[\s;]|doas[\s;]|pkexec[\s;]|format c:|mkfs\./i.test(cmd);
    if (blocked) return { code: -1, output: 'Blocked by SPS Forge security guard: destructive or privileged commands are never allowed.' };
    return { code: 0, output: `[Preview sandbox] Executed: ${cmd}\nFiles: ${Object.keys(previewFiles).join(', ') || '(empty)'}` };
  }
  $('btn-term-run').addEventListener('click', async () => {
    const cmd = $('term-cmd').value.trim();
    if (!cmd) return;
    $('term-out').textContent += `\n$ ${cmd}\nRunning...`;
    const res = await runSandboxCmd(cmd, 'ai');
    $('term-out').textContent += `\n${res.output}\n[exit ${res.code}]\n`;
    $('term-out').scrollTop = $('term-out').scrollHeight;
    refreshFiles();
  });
  $('term-cmd').addEventListener('keydown', (e) => { if (e.key === 'Enter') $('btn-term-run').click(); });

  async function refreshLogs() {
    const res = await api('/api/sandbox/log');
    if (res && res.logs) {
      $('sb-logs').textContent = res.logs.slice(-30).reverse().map((l) => `[${l.ts}] (${l.origin}, rc=${l.code}) ${l.cmd}\n${l.output}`).join('\n---\n') || 'No runs yet.';
    }
  }
  $('btn-logs-refresh').addEventListener('click', refreshLogs);

  // ---- Sandbox Tools View (Grep, Edit, ZIP64, Pkg, Tests) ----
  $('btn-run-grep').addEventListener('click', async () => {
    const q = $('grep-query').value.trim();
    if (!q) return;
    const res = await api('/api/sandbox/files/grep', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ path: '', query: q }),
    });
    if (res && res.ok) {
      $('grep-out').textContent = res.matches.length
        ? res.matches.map((m) => `${m.file}:${m.line}: ${m.text}`).join('\n')
        : 'No matches found inside sandbox.';
    } else {
      const hits = [];
      Object.entries(previewFiles).forEach(([fn, txt]) => {
        txt.split('\n').forEach((ln, i) => { if (ln.includes(q)) hits.push(`${fn}:${i + 1}: ${ln}`); });
      });
      $('grep-out').textContent = hits.join('\n') || 'No matches found (preview mode).';
    }
  });

  $('btn-run-edit').addEventListener('click', async () => {
    const path = $('edit-path').value.trim();
    const oldText = $('edit-old').value;
    const newText = $('edit-new').value;
    if (!path || !oldText) { toast('Edit File', 'Enter a sandbox file path and exact oldText.', 'warn'); return; }
    const res = await api('/api/sandbox/files/edit', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ path, oldText, newText }),
    });
    if (res && res.ok) {
      toast('Edited', `Updated ${path} inside sandbox.`, 'ok');
      refreshFiles();
    } else if (!res && previewFiles[path] !== undefined) {
      if (!previewFiles[path].includes(oldText)) { toast('Not found', 'oldText not found in file.', 'warn'); return; }
      previewFiles[path] = previewFiles[path].replace(oldText, newText);
      toast('Edited (preview)', `Updated ${path}.`, 'ok');
      refreshFiles();
    } else {
      toast('Edit failed', res && res.error ? res.error : 'File not found in sandbox.', 'bad');
    }
  });

  $('btn-run-zip').addEventListener('click', async () => {
    const source = $('zip-src').value.trim();
    const output = $('zip-out').value.trim() || 'backup_big.zip';
    const res = await api('/api/sandbox/zip', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ source, output }),
    });
    toast('ZIP64 Archive', res ? res.output : `Preview mode: streaming ZIP64 "${output}" configured (1 GB+ safe).`, res && res.code === 0 ? 'ok' : '');
    refreshFiles();
  });

  $('btn-run-pkg').addEventListener('click', async () => {
    const manager = $('pkg-mgr').value;
    const pkg = $('pkg-name').value.trim();
    if (!pkg) return;
    const res = await api('/api/sandbox/pkg', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ manager, package: pkg }),
    });
    toast('Package Setup', res ? res.output.slice(0, 180) : 'Preview mode: enable Net ON inside C++ host to install.', res && res.code === 0 ? 'ok' : 'warn');
  });

  $('btn-run-tests').addEventListener('click', async () => {
    const res = await api('/api/sandbox/test', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ cmd: '' }),
    });
    toast('Test Suite', res ? res.output.slice(0, 180) : 'Preview mode: auto-detects pytest / npm test / cargo test.', res && res.code === 0 ? 'ok' : '');
  });

  // ---- Chat & Agent Composer ----
  const MAX_RENDERED_MESSAGES = 150; // cap DOM growth over a long session (RAM shared with the LLM)
  function appendMsg(role, html) {
    const welcome = $('chat-welcome');
    if (welcome) welcome.remove();
    const inner = $('chat-inner');
    const div = document.createElement('div');
    div.className = 'msg ' + role;
    div.innerHTML = role === 'user'
      ? `<div class="bubble">${html}</div>`
      : `<div class="ai-head"><span class="ai-mark">✦</span> SPS Forge</div><div class="bubble">${html}</div>`;
    inner.appendChild(div);
    // BUG FIX (RAM): this previously appended forever with no cap — a long chat/agent session
    // (this app's core use case) would keep every message's full HTML in the DOM indefinitely.
    // Drop the oldest rendered messages once there are too many; the underlying session/sandbox
    // data isn't affected, only what's kept rendered in the browser view.
    while (inner.children.length > MAX_RENDERED_MESSAGES) inner.removeChild(inner.firstChild);
    $('chat-scroll').scrollTop = $('chat-scroll').scrollHeight;
  }

  function addHistory(text) {
    history.unshift(text.slice(0, 40));
    history = history.slice(0, 12);
    $('history-list').innerHTML = history.map((h) => `<button class="hist-item">${esc(h)}</button>`).join('');
  }

  async function sendChat(override) {
    const inp = $('chat-input');
    const txt = (override ?? inp.value).trim();
    if (!txt) return;
    inp.value = '';
    addHistory(txt);
    appendMsg('user', esc(txt));

    const mode = $('mode-select').value;
    if (mode === 'dolive') { showView('dolive'); runSkydiveDemo(); return; }
    if (mode === 'special') {
      appendMsg('ai', `<span class="pill" style="background:color-mix(in srgb, var(--special) 18%, transparent);color:var(--special);border-color:color-mix(in srgb, var(--special) 35%, var(--line));">PRO · Special mode</span><br><br>Running a deeper, multi-pass audit inside the sandbox before answering — this mode trades a little extra time for higher-precision review (code audits, cross-file consistency, deep analysis), matching the native app's Special mode.`);
      const res = await runSandboxCmd(`grep -rn "TODO\\|FIXME\\|XXX" . 2>/dev/null | head -50 || true`, 'ai');
      appendMsg('ai', `Deep-analysis pass: scanned the sandbox for TODO/FIXME markers and open issues as a starting point.<pre>${esc(res.output || 'No TODO/FIXME markers found — sandbox looks clean so far.')}</pre>Ask a specific question and I will go deeper on that file or area.`);
      return;
    }
    if (mode === 'voice' || /song|lyrics|rap|lullaby|bengali|hindi/i.test(txt)) {
      $('voice-cmd').value = txt;
      generateSmartVoiceAndLyrics();
      showView('voice');
      appendMsg('ai', `Opened the <strong>Voice &amp; Lyrics Studio</strong> and generated structured lyrics tuned for a 16 GB RAM CPU-only PC.`);
      return;
    }

    if (/^grep\s+/i.test(txt)) {
      const q = txt.replace(/^grep\s+/i, '').replace(/\s+in sandbox.*/i, '').trim();
      $('grep-query').value = q;
      $('btn-run-grep').click();
      appendMsg('ai', `Ran <strong>grep</strong> for <code>${esc(q)}</code> inside the sandbox. Results are open in <strong>Sandbox Tools</strong>.<pre>${esc($('grep-out').textContent)}</pre>`);
      return;
    }

    if (/zip64|backup\.zip|big zip/i.test(txt)) {
      const res = await api('/api/sandbox/zip', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ source: '', output: 'backup.zip' }),
      });
      appendMsg('ai', `Streaming <strong>ZIP64</strong> archive command completed (1 GB+ safe, low RAM usage):<pre>${esc(res ? res.output : 'ZIP64 ready: run inside the C++20 host to write backup.zip in the isolated sandbox.')}</pre>`);
      return;
    }

    if (/sandbox check|list files|run\s+ls/i.test(txt)) {
      const res = await runSandboxCmd('ls -la', 'ai');
      appendMsg('ai', `Checked the isolated sandbox (strict jail ON, Internet ${sandboxNetOn ? 'ON' : 'OFF'}):<pre>${esc(res.output)}</pre>`);
      return;
    }

    appendMsg('ai', `Got it. In <strong>${esc(mode)}</strong> mode with <strong>${esc($('perm-select').value)}</strong> permissions, all file edits, grep searches, package installs, tests, and ZIP64 archives stay strictly inside the isolated SPS Forge sandbox.`);
  }
  $('btn-send').addEventListener('click', () => sendChat());
  $('chat-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); sendChat(); }
  });
  document.querySelectorAll('.starter-card').forEach((c) => c.addEventListener('click', () => sendChat(c.dataset.prompt)));
  $('btn-new-chat').addEventListener('click', () => {
    $('chat-inner').innerHTML = `<div class="claude-welcome" id="chat-welcome"><div class="claude-spark">✦</div><h1>New sandbox session</h1><p>Ask anything, grep or edit sandbox files, run commands, or switch to Do Live or Voice &amp; Lyrics.</p></div>`;
    showView('chat');
  });

  // ---- ADVANCED DO LIVE STAGE (Skydive-style with Real Animated Cursor) ----
  const cursor = $('sim-cursor');
  const stage = $('dl-stage');
  const cLabel = $('sim-cursor-label');

  function setDlBusy(busy) {
    $('dl-live-pill').classList.toggle('busy', busy);
    stage.classList.toggle('stage-busy', busy);
  }
  function setDlProgress(pct) {
    const fill = $('dl-progress-fill');
    if (fill) fill.style.width = Math.max(0, Math.min(100, pct)) + '%';
  }
  function logTimeline(text, active = true) {
    const tl = $('dl-timeline');
    tl.querySelectorAll('.dl-step').forEach((s) => s.classList.remove('active'));
    const d = new Date();
    const ts = `${String(d.getMinutes()).padStart(2, '0')}:${String(d.getSeconds()).padStart(2, '0')}`;
    const row = document.createElement('div');
    row.className = 'dl-step' + (active ? ' active' : '');
    row.innerHTML = `<span>${esc(text)}</span><span class="mut mono">${ts}</span>`;
    tl.prepend(row);
    // Cap the visible history so a long Do Live session never grows the DOM unbounded on a
    // 16GB machine — this previously had no limit at all.
    const rows = tl.querySelectorAll('.dl-step');
    for (let i = 40; i < rows.length; i++) rows[i].remove();
    $('dl-pill-status').textContent = text;
    const pillEl = $('dl-live-pill');
    if (pillEl) {
      // Update the visible text node after the live-dot span, keeping the dot element itself.
      const textNode = pillEl.lastChild;
      if (textNode && textNode.nodeType === Node.TEXT_NODE) textNode.textContent = ' ' + text;
    }
  }

  function clearCtxMenus() { stage.querySelectorAll('.sim-ctx-menu').forEach((m) => m.remove()); }

  function spawnRipple(x, y, kind = 'left') {
    const r = document.createElement('div');
    r.className = 'sim-ripple ' + (kind === 'right' ? 'right' : '');
    r.style.left = x + 'px';
    r.style.top = y + 'px';
    stage.appendChild(r);
    setTimeout(() => r.remove(), 650);
  }

  function moveCursorTo(x, y, label = 'SPS AI') {
    cursor.style.left = x + 'px';
    cursor.style.top = y + 'px';
    cLabel.textContent = label;
    $('dl-cursor-coords').textContent = `x: ${Math.round(x)}, y: ${Math.round(y)}`;
  }

  function targetCenter(el) {
    const sr = stage.getBoundingClientRect();
    const er = el.getBoundingClientRect();
    return { x: er.left - sr.left + er.width / 2, y: er.top - sr.top + er.height / 2 };
  }

  function showContextMenu(x, y) {
    clearCtxMenus();
    const m = document.createElement('div');
    m.className = 'sim-ctx-menu';
    m.style.left = Math.min(x + 8, stage.clientWidth - 185) + 'px';
    m.style.top = Math.min(y + 8, stage.clientHeight - 130) + 'px';
    m.innerHTML = `<div class="sel">Edit inside sandbox</div><div>Grep references</div><div>Copy relative path</div><div>Add to ZIP64 archive</div>`;
    stage.appendChild(m);
    setTimeout(() => m.remove(), 1700);
  }

  function doWait(ms) {
    const spd = parseFloat($('dl-speed').value) || 1;
    return new Promise((res) => { dlTimer = setTimeout(res, ms / spd); });
  }

  async function runSkydiveDemo() {
    if (dlRunning) return;
    dlRunning = true;
    setDlBusy(true);
    setDlProgress(0);
    clearCtxMenus();
    api('/api/do_live/start', { method: 'POST' });
    $('dl-editor').textContent = 'Starting Skydive live demo...';

    const steps = [
      async () => {
        const p = targetCenter($('dl-t-files'));
        moveCursorTo(p.x, p.y, 'Move → Files');
        $('dl-t-files').classList.add('hovered');
        logTimeline('Glided cursor to Sandbox Files');
      },
      async () => {
        const p = targetCenter($('dl-t-files'));
        spawnRipple(p.x, p.y, 'left');
        logTimeline('Left-click on Sandbox Files');
        $('dl-doc-title').textContent = 'app.py (sandbox)';
        $('dl-t-files').classList.remove('hovered');
      },
      async () => {
        const p = targetCenter($('dl-t-grep'));
        moveCursorTo(p.x, p.y, 'Right-click');
        $('dl-t-grep').classList.add('hovered');
        await doWait(500);
        spawnRipple(p.x, p.y, 'right');
        showContextMenu(p.x, p.y);
        logTimeline('Right-click context menu opened');
        $('dl-t-grep').classList.remove('hovered');
      },
      async () => {
        const p = targetCenter($('dl-editor'));
        moveCursorTo(p.x - 40, p.y, 'Typing...');
        spawnRipple(p.x - 40, p.y, 'left');
        $('dl-editor').textContent = '';
        const txt = 'def run_safe():\n    return "Sandbox OK"';
        for (let i = 0; i < txt.length && dlRunning; i++) {
          $('dl-editor').textContent += txt[i];
          await doWait(28);
        }
        logTimeline('Typed code directly into sandbox editor');
      },
      async () => {
        const p = targetCenter($('dl-t-test'));
        moveCursorTo(p.x, p.y, 'Double-click');
        $('dl-t-test').classList.add('hovered');
        spawnRipple(p.x, p.y, 'left');
        await doWait(180);
        spawnRipple(p.x, p.y, 'left');
        logTimeline('Double-click: ran tests (all green)');
        $('dl-t-test').classList.remove('hovered');
      },
    ];

    for (let i = 0; i < steps.length; i++) {
      if (!dlRunning) break;
      await steps[i]();
      setDlProgress(((i + 1) / steps.length) * 100);
      await doWait(950);
    }
    dlRunning = false;
    setDlBusy(false);
    cLabel.textContent = 'Idle';
    logTimeline('Skydive demo finished', false);
    api('/api/do_live/stop', { method: 'POST' });
  }

  function dlHardStop(message) {
    dlRunning = false;
    if (dlTimer) clearTimeout(dlTimer);
    clearCtxMenus();
    setDlBusy(false);
    setDlProgress(0);
    // Clear any "hovered" highlight left on a target button mid-step.
    stage.querySelectorAll('.dl-target.hovered').forEach((el) => el.classList.remove('hovered'));
    api('/api/do_live/stop', { method: 'POST' });
    logTimeline(message, false);
  }

  $('btn-dl-demo').addEventListener('click', runSkydiveDemo);
  $('btn-dl-stop').addEventListener('click', () => dlHardStop('Stopped Do Live immediately'));

  // ---- REAL-TIME interaction: clicking/right-clicking the stage itself moves the cursor and
  // fires the matching ripple/context-menu animation AT the real click point, live — not just
  // during the scripted demo. This is the fix for "see the screen in real time" / "perfect
  // left or right clicks": previously the only way to see a ripple/menu was the canned demo
  // or the side quick-action buttons, which always targeted the same couple of fixed spots.
  stage.addEventListener('click', (e) => {
    if (!$('chk-dl-follow').checked) return;
    if (e.target.closest('.sim-ctx-menu')) return; // clicking a context-menu item is handled separately
    const sr = stage.getBoundingClientRect();
    const x = e.clientX - sr.left;
    const y = e.clientY - sr.top;
    clearCtxMenus();
    moveCursorTo(x, y, 'Left click');
    spawnRipple(x, y, 'left');
    const target = e.target.closest('.dl-target');
    if (target) {
      target.classList.add('hovered');
      setTimeout(() => target.classList.remove('hovered'), 420);
      logTimeline(`Live left-click: ${target.dataset.label || target.textContent.trim()}`);
    } else {
      logTimeline('Live left-click on stage');
    }
  });
  stage.addEventListener('dblclick', (e) => {
    if (!$('chk-dl-follow').checked) return;
    const sr = stage.getBoundingClientRect();
    const x = e.clientX - sr.left;
    const y = e.clientY - sr.top;
    moveCursorTo(x, y, 'Double click');
    spawnRipple(x, y, 'left');
    setTimeout(() => spawnRipple(x, y, 'left'), 160);
    logTimeline('Live double-click on stage');
  });
  stage.addEventListener('contextmenu', (e) => {
    if (!$('chk-dl-follow').checked) return;
    e.preventDefault();
    const sr = stage.getBoundingClientRect();
    const x = e.clientX - sr.left;
    const y = e.clientY - sr.top;
    moveCursorTo(x, y, 'Right click');
    spawnRipple(x, y, 'right');
    showContextMenu(x, y);
    logTimeline('Live right-click context menu');
  });
  stage.addEventListener('wheel', (e) => {
    if (!$('chk-dl-follow').checked) return;
    const sr = stage.getBoundingClientRect();
    moveCursorTo(e.clientX - sr.left, e.clientY - sr.top, e.deltaY > 0 ? 'Scroll ↓' : 'Scroll ↑');
  }, { passive: true });
  $('btn-dl-float').addEventListener('click', () => {
    $('do-live-pill').classList.remove('hidden');
    showView('chat');
  });
  $('btn-dl-pill-expand').addEventListener('click', () => { $('do-live-pill').classList.add('hidden'); showView('dolive'); });
  $('btn-dl-pill-stop').addEventListener('click', () => { dlHardStop('Stopped from floating pill'); $('do-live-pill').classList.add('hidden'); });

  // Manual quick cursor actions
  $('btn-dl-left').addEventListener('click', () => {
    const p = targetCenter($('dl-t-edit')); moveCursorTo(p.x, p.y, 'Left click');
    spawnRipple(p.x, p.y, 'left'); logTimeline('Left-click action executed');
  });
  $('btn-dl-right').addEventListener('click', () => {
    const p = targetCenter($('dl-editor')); moveCursorTo(p.x, p.y, 'Right click');
    spawnRipple(p.x, p.y, 'right'); showContextMenu(p.x, p.y); logTimeline('Right-click context menu shown');
  });
  $('btn-dl-double').addEventListener('click', () => {
    const p = targetCenter($('dl-t-test')); moveCursorTo(p.x, p.y, 'Double click');
    spawnRipple(p.x, p.y, 'left'); setTimeout(() => spawnRipple(p.x, p.y, 'left'), 180); logTimeline('Double-click executed');
  });
  $('btn-dl-scroll').addEventListener('click', () => {
    const p = targetCenter($('dl-editor')); moveCursorTo(p.x + 80, p.y + 10, 'Scroll ↓');
    logTimeline('Scrolled view down smoothly');
  });
  $('btn-dl-type').addEventListener('click', () => {
    $('dl-editor').textContent = 'Typed live inside the sandbox editor with zero host risk.';
    logTimeline('Typed text into active field');
  });

  // ---- SMART VOICE & LYRICS STUDIO (16GB RAM CPU-ONLY) ----
  // Honest scope: there is no real music/audio-generation model running anywhere here — that
  // needs a GPU-class model this app explicitly avoids depending on. What this section does
  // for real: (1) detects an Ollama server on 127.0.0.1:11434 and uses whatever local model is
  // installed to write each section of a song ONE PART AT A TIME (so RAM/CPU load per call
  // stays small and steady instead of asking for one giant generation), (2) falls back to a
  // topic-aware offline template writer when no local model is reachable, (3) merges every part
  // into one long structured lyric sheet that can genuinely run 5+ minutes when sung/spoken
  // part-by-part, and (4) plays it back with the browser's own speech synthesis plus a small
  // Web-Audio synthesized backing pad (oscillator chords) as a real, lightweight instrumental.
  const waveWrap = $('wave-wrap');
  for (let i = 0; i < 32; i++) {
    const b = document.createElement('div');
    b.className = 'wave-bar';
    b.style.animationDelay = (i * 0.06) + 's';
    waveWrap.appendChild(b);
  }

  let currentParts = []; // [{label, text}] for the most recently generated song
  let songPlaybackToken = 0; // bumped on Stop so an in-flight playback loop halts cleanly

  function detectLang(cmd, forced) {
    if (forced && forced !== 'auto') return forced;
    const l = cmd.toLowerCase();
    if (/bengali|bangla|বাংলা/.test(l)) return 'bn';
    if (/hindi|हिन्दी|हिंदी/.test(l)) return 'hi';
    if (/spanish|español/.test(l)) return 'es';
    if (/french|français/.test(l)) return 'fr';
    if (/japanese|日本語/.test(l)) return 'ja';
    if (/korean|한국어/.test(l)) return 'ko';
    if (/arabic|العربية/.test(l)) return 'ar';
    return 'en';
  }

  const LANG_NAMES = { en: 'English', hi: 'Hindi', bn: 'Bengali', es: 'Spanish', fr: 'French', ja: 'Japanese', ko: 'Korean', ar: 'Arabic' };

  const STOPWORDS = new Set(['a', 'an', 'the', 'of', 'in', 'on', 'at', 'for', 'to', 'and', 'or', 'about', 'song', 'rap', 'lullaby', 'acoustic', 'slow', 'fast', 'energetic', 'emotional', 'calm']);
  function topicWords(cmd) {
    const words = cmd.toLowerCase().replace(/[^\p{L}\p{N}\s]/gu, '').split(/\s+/).filter(Boolean);
    const kept = words.filter((w) => !STOPWORDS.has(w) && w.length > 2);
    return kept.length ? kept : ['quiet nights', 'new beginnings'];
  }

  // Non-English part templates keep the existing (already decent) per-language flavor and weave
  // the topic in; English gets the richer, topic-woven templates below since fully hand-writing
  // natural verse/chorus/bridge templates in 8 languages is out of scope for an offline fallback.
  const NON_EN_PACKS = {
    bn: { intro: '(নরম গিটার ও বৃষ্টির শব্দ)', verse: 'রাতের আকাশে জমে থাকা কথা,\nতোমার স্মৃতিতে ভিজে যায় পাতা।\nশহরের আলো নিভে আসে ধীরে,\nনতুন ভোর জাগে মনের গভীরে।', chorus: 'বৃষ্টি হয়ে ঝরে পড়ো আজ,\nথেমে যাক যত পুরোনো সাজ।\nএই সুরে আজ ভাসুক প্রাণ,\nহৃদয়ে বাজুক নতুন গান।', bridge: 'থামুক সময়, থামুক ক্লান্তি,\nভেতরে জাগুক নতুন শান্তি।', outro: '(থেমে যায় সুর — {topic})' },
    hi: { intro: '(Soft acoustic melody)', verse: 'रातों के सन्नाटे में ख़्वाब जगे हैं,\nतेरे मेरे दिल के राग जुड़े हैं।\nहर धड़कन में तेरा ही नाम रहे,\nचलते रहें हम, चाहे थाम ले समय।', chorus: 'उड़ चलें आसमान के पार,\nछोड़ दें सारे डर और हार।\nये धुन है अपनी, ये है नई सुबह,\nदिल से गाएँ हम बिना किसी वजह।', bridge: 'थोड़ा रुककर फिर से चलें,\nहर मुश्किल को पीछे छोड़ चलें।', outro: '({topic} — धीरे-धीरे थमता सुर)' },
    es: { intro: '(Acordes suaves)', verse: 'Bajo la luna brilla el camino,\nCada silencio guarda un destino.\nRespira lento, deja el ayer,\nUn nuevo día va a florecer.', chorus: 'Canta conmigo sin mirar atrás,\nLa luz regresa y trae la paz.', bridge: 'Un momento para respirar,\nY volver a empezar.', outro: '({topic} — se apaga la melodía)' },
    fr: { intro: "(Guitare douce)", verse: "Sous le ciel calme la nuit s'éveille,\nChaque pensée doucement sommeille.\nUn vent léger porte nos espoirs,\nLoin des nuages et loin du noir.", chorus: 'Chante avec moi vers le matin,\nLa mélodie trace notre chemin.', bridge: 'Un instant suspendu dans le temps,\nPour respirer entre deux vents.', outro: '({topic} — la mélodie s\'éteint doucement)' },
    ja: { intro: '(静かなアコースティック)', verse: '静かな夜に光が揺れて、\n遠い記憶がそっと響く。', chorus: 'このメロディーを胸に抱いて、\n新しい朝へ歩いていこう。', bridge: '少しだけ立ち止まって、\nまた一歩を踏み出そう。', outro: '({topic} — 静かに消えていく旋律)' },
    ko: { intro: '(잔잔한 멜로디)', verse: '조용한 밤하늘 아래 서서,\n작은 별빛에 마음을 담아.', chorus: '이 노래처럼 흘러가자,\n새로운 내일이 우리를 불러.', bridge: '잠시 멈춰 숨을 고르고,\n다시 한 걸음 내딛어.', outro: '({topic} — 서서히 잦아드는 멜로디)' },
    ar: { intro: '(لحن هادئ)', verse: 'في سكون الليل تحلو الحكايات،\nوتمضي بعيداً كل اللحظات.', chorus: 'نغني للأمل في كل صباح،\nوالنور يملأ القلب ارتياح.', bridge: 'لحظة صمت بين الكلمات،\nثم نعود من جديد بثبات.', outro: '({topic} — يخفت اللحن بهدوء)' },
  };

  const EN_VERSE_LINES = [
    'Shadows settle softly as the city slows down',
    'Holding onto sparks of "{topic}" tonight',
    'Every quiet heartbeat makes a steady little sound',
    'Building something honest, step by step, in the light',
    'Somewhere between the static and the calm',
    'I keep circling back to "{topic}" like a song',
    'Counting every mile like a slow, open palm',
    'Learning how to carry what it means to belong',
  ];
  const EN_CHORUS_LINES = [
    'Let the melody carry us higher tonight',
    'Turn every heavy thought into calm, golden light',
    'No rush, no noise, just rhythm and grace',
    'Finding our voice in this peaceful place',
    'This is "{topic}" written out loud',
  ];
  const EN_BRIDGE_LINES = [
    'Step by step we learn to stay',
    'Turning yesterday into a brighter day',
    'Quiet for a moment, then we rise again',
    'Some things take longer, some things just remain',
  ];

  function pick(arr, seed) { return arr[seed % arr.length]; }

  // Builds ONE part of the song (the "chunked" generation step). Deliberately tiny and
  // deterministic-ish so it can run as many times as the song needs without drifting into
  // an unbounded or runaway generation on a CPU-only machine.
  function buildPartFallback(partLabel, lang, topic, partIndex) {
    const kind = /intro/i.test(partLabel) ? 'intro'
      : /outro/i.test(partLabel) ? 'outro'
      : /chorus/i.test(partLabel) ? 'chorus'
      : /bridge/i.test(partLabel) ? 'bridge'
      : 'verse';
    if (lang !== 'en') {
      const pack = NON_EN_PACKS[lang] || NON_EN_PACKS.hi;
      const body = (pack[kind] || pack.verse).replace('{topic}', topic);
      return `[${partLabel}]\n${body}`;
    }
    if (kind === 'intro') return `[${partLabel}]\n(Warm instrumental intro — soft pad, "${topic}" theme)`;
    if (kind === 'outro') return `[${partLabel}]\n(${topic} — the melody fades out slowly)`;
    const lines = kind === 'chorus' ? EN_CHORUS_LINES : kind === 'bridge' ? EN_BRIDGE_LINES : EN_VERSE_LINES;
    const body = [0, 1, 2, 3].map((i) => pick(lines, partIndex + i).replace('{topic}', topic)).join(',\n') + '.';
    return `[${partLabel}]\n${body}`;
  }

  async function detectOllama() {
    try {
      const ctrl = new AbortController();
      const t = setTimeout(() => ctrl.abort(), 1200);
      const r = await fetch('http://127.0.0.1:11434/api/tags', { signal: ctrl.signal });
      clearTimeout(t);
      if (!r.ok) return null;
      const j = await r.json();
      const models = (j && j.models) || [];
      return models.length ? models[0].name : null;
    } catch {
      return null; // offline, CORS-blocked, or not installed — all handled the same way: fall back
    }
  }

  async function generatePartViaOllama(model, partLabel, lang, style, topic) {
    const prompt = `Write the "${partLabel}" section of a ${style} song in ${LANG_NAMES[lang] || 'English'} about: ${topic}. 2 to 4 short lines only, no explanations, no extra commentary — just the lyric lines.`;
    try {
      const ctrl = new AbortController();
      const t = setTimeout(() => ctrl.abort(), 20000); // a single small part should be fast; don't hang the whole song on one slow call
      const r = await fetch('http://127.0.0.1:11434/api/generate', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        signal: ctrl.signal,
        body: JSON.stringify({ model, prompt, stream: false, options: { num_predict: 120 } }),
      });
      clearTimeout(t);
      if (!r.ok) return null;
      const j = await r.json();
      const text = (j && j.response || '').trim();
      return text ? `[${partLabel}]\n${text}` : null;
    } catch {
      return null;
    }
  }

  const SONG_STRUCTURES = {
    short: ['Intro', 'Verse 1', 'Chorus', 'Outro'],
    medium: ['Intro', 'Verse 1', 'Chorus', 'Verse 2', 'Chorus', 'Bridge', 'Chorus', 'Outro'],
    long: ['Intro', 'Verse 1', 'Chorus', 'Verse 2', 'Chorus', 'Bridge', 'Verse 3', 'Chorus', 'Verse 4', 'Chorus', 'Bridge 2', 'Verse 5', 'Chorus', 'Outro'],
  };
  const PART_SECONDS = { intro: 14, outro: 16, chorus: 15, bridge: 18, verse: 21 };
  function partKindSeconds(label) {
    const k = /intro/i.test(label) ? 'intro' : /outro/i.test(label) ? 'outro' : /chorus/i.test(label) ? 'chorus' : /bridge/i.test(label) ? 'bridge' : 'verse';
    return PART_SECONDS[k];
  }
  function formatDuration(totalSeconds) {
    const m = Math.floor(totalSeconds / 60);
    const s = Math.round(totalSeconds % 60);
    return `${m}:${String(s).padStart(2, '0')}`;
  }

  function currentStyleAndLang() {
    const cmd = $('voice-cmd').value.trim() || 'Calm acoustic song about peaceful nights';
    const lang = detectLang(cmd, $('voice-lang').value);
    const styleSel = $('voice-style').value;
    const style = styleSel === 'auto' ? (/rap|gym|fast|energy/i.test(cmd) ? 'rap' : /lofi|chill|night/i.test(cmd) ? 'lofi' : 'acoustic') : styleSel;
    const bpm = style === 'rap' ? 128 : style === 'lofi' ? 78 : style === 'cinematic' ? 84 : 96;
    return { cmd, lang, style, bpm };
  }

  function applyRamEstimate(style) {
    const estGb = style === 'cinematic' ? 3.4 : style === 'rap' ? 2.6 : 2.1;
    $('cpu-ram-txt').textContent = `~${estGb} GB / 16 GB CPU`;
    $('cpu-ram-fill').style.width = `${Math.round((estGb / 16) * 100)}%`;
  }

  // "Quick Lyrics" — single short verse+chorus, instant, no chunking (unchanged fast path).
  function generateSmartVoiceAndLyrics() {
    const { cmd, lang, style, bpm } = currentStyleAndLang();
    const topic = topicWords(cmd).join(' ');
    currentLangCode = lang;
    currentSongTitle = 'sps_' + lang + '_' + style;
    const parts = ['Intro', 'Verse 1', 'Chorus', 'Outro'].map((label, i) => ({ label, text: buildPartFallback(label, lang, topic, i) }));
    currentParts = parts;
    currentLyrics = parts.map((p) => p.text).join('\n\n');
    $('lyrics-out').textContent = currentLyrics;
    $('voice-detected').textContent = `${LANG_NAMES[lang]} · ${style}`;
    $('voice-bpm').textContent = `${bpm} BPM`;
    $('voice-duration').textContent = formatDuration(parts.reduce((a, p) => a + partKindSeconds(p.label), 0));
    applyRamEstimate(style);
    toast('Lyrics Generated', `Detected ${LANG_NAMES[lang]} (${style}) · optimized for 16 GB RAM CPU.`, 'ok');
  }
  $('btn-voice-gen').addEventListener('click', generateSmartVoiceAndLyrics);
  $('voice-cmd').addEventListener('keydown', (e) => { if (e.key === 'Enter') generateSmartVoiceAndLyrics(); });

  // "Generate Full Song" — the real chunked pipeline: one part at a time, progress shown,
  // merged into a single long structure at the end (5+ minutes on the "long" setting).
  let fullSongBusy = false;
  async function generateFullSongChunked() {
    if (fullSongBusy) return;
    fullSongBusy = true;
    const { cmd, lang, style, bpm } = currentStyleAndLang();
    const topic = topicWords(cmd).join(' ');
    currentLangCode = lang;
    currentSongTitle = 'sps_' + lang + '_' + style + '_full';
    const lengthKey = $('voice-length').value;
    const structure = SONG_STRUCTURES[lengthKey] || SONG_STRUCTURES.long;

    const progressWrap = $('voice-progress-wrap');
    progressWrap.classList.remove('hidden');
    $('btn-voice-gen-full').disabled = true;
    $('lyrics-out').innerHTML = '';

    const model = await detectOllama();
    const engineEl = $('voice-engine-pill');
    if (model) { engineEl.textContent = `Engine: Ollama (${model})`; engineEl.className = 'pill ok'; }
    else { engineEl.textContent = 'Engine: offline template (no local Ollama found)'; engineEl.className = 'pill warn'; }

    const parts = [];
    for (let i = 0; i < structure.length; i++) {
      const label = structure[i];
      $('voice-progress-text').textContent = `Generating part ${i + 1}/${structure.length}: ${label}...`;
      $('voice-progress-fill').style.width = `${Math.round((i / structure.length) * 100)}%`;
      let text = model ? await generatePartViaOllama(model, label, lang, style, topic) : null;
      if (!text) text = buildPartFallback(label, lang, topic, i);
      parts.push({ label, text });
      $('lyrics-out').innerHTML += `<div><span class="voice-part-tag">${esc(label)}</span></div><div style="margin:2px 0 14px;">${esc(text.replace(/^\[.*?\]\n/, ''))}</div>`;
      $('lyrics-out').scrollTop = $('lyrics-out').scrollHeight;
      // Small yield between parts keeps the UI responsive and mirrors a real "one chunk at a
      // time" generation cadence instead of one giant blocking call.
      await new Promise((r) => setTimeout(r, 60));
    }
    $('voice-progress-fill').style.width = '100%';
    $('voice-progress-text').textContent = `Done — ${structure.length} parts merged.`;

    currentParts = parts;
    currentLyrics = parts.map((p) => p.text).join('\n\n');
    $('lyrics-out').textContent = currentLyrics;
    $('voice-detected').textContent = `${LANG_NAMES[lang]} · ${style}`;
    $('voice-bpm').textContent = `${bpm} BPM`;
    const totalSeconds = parts.reduce((a, p) => a + partKindSeconds(p.label), 0);
    $('voice-duration').textContent = `~${formatDuration(totalSeconds)} total`;
    applyRamEstimate(style);
    fullSongBusy = false;
    $('btn-voice-gen-full').disabled = false;
    toast('Full Song Generated', `Built ${structure.length} parts (~${formatDuration(totalSeconds)}) and merged them into one song.`, 'ok');
  }
  $('btn-voice-gen-full').addEventListener('click', generateFullSongChunked);

  // Check Ollama availability once on load so the pill isn't stuck at "checking…" forever.
  detectOllama().then((model) => {
    const engineEl = $('voice-engine-pill');
    if (model) { engineEl.textContent = `Engine: Ollama (${model})`; engineEl.className = 'pill ok'; }
    else { engineEl.textContent = 'Engine: offline template ready'; engineEl.className = 'pill warn'; }
  });

  $('btn-lyrics-copy').addEventListener('click', async () => {
    if (!currentLyrics) return;
    try { await navigator.clipboard.writeText(currentLyrics); toast('Copied', 'Lyrics copied to clipboard.', 'ok'); }
    catch { toast('Copy', 'Select lyrics text to copy.', 'warn'); }
  });
  $('btn-lyrics-save').addEventListener('click', async () => {
    if (!currentLyrics) generateSmartVoiceAndLyrics();
    const fname = `${currentSongTitle}.txt`;
    const res = await api('/api/sandbox/files/write', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ path: fname, content: currentLyrics }),
    });
    if (!res) previewFiles[fname] = currentLyrics;
    toast('Saved to Sandbox', `Wrote ${fname} inside isolated sandbox.`, 'ok');
    refreshFiles();
  });
  $('btn-lyrics-lrc').addEventListener('click', async () => {
    if (!currentLyrics) generateSmartVoiceAndLyrics();
    const lines = currentLyrics.split('\n').filter((l) => l.trim() && !l.startsWith('['));
    const lrc = lines.map((l, i) => `[00:${String(i * 4).padStart(2, '0')}.00] ${l}`).join('\n');
    const fname = `${currentSongTitle}.lrc`;
    const res = await api('/api/sandbox/files/write', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ path: fname, content: lrc }),
    });
    if (!res) previewFiles[fname] = lrc;
    toast('Exported .lrc', `Saved synced lyrics ${fname} in sandbox.`, 'ok');
    refreshFiles();
  });

  // ---- audio.cpp integration (real local TTS + best-effort real music generation) ----
  // audio.cpp (https://github.com/0xShug0/audio.cpp) is a ggml-based local inference engine,
  // the audio counterpart to llama.cpp, with CPU-capable TTS and genuine music-generation
  // models (ace_step, yue2, stable_audio, etc). When it's running locally, this upgrades Voice
  // Studio from browser speech synthesis + a synthesized placeholder pad to real generated
  // audio. Two endpoints are used with confidence, straight from audio.cpp's own server docs:
  // GET /health (liveness) and POST /v1/audio/speech (TTS, OpenAI-speech-shaped: {model, input,
  // voice} -> WAV bytes). The generic POST /v1/tasks/run endpoint (used for music-generation
  // families, which aren't plain TTS) is called on a best-effort basis: its exact field names
  // can vary by the model/version installed, so on any failure this silently falls back to the
  // synthesized pad rather than erroring — if you want real generated backing tracks working
  // reliably, check your server's live GET /openapi.json and adjust AUDIOCPP_MUSIC_TASK below
  // to match. audio.cpp's own default port (8080) collides with this app's llama-server
  // default, hence the suggested 8090 — change the URL field if yours runs elsewhere.
  let audiocppAvailable = false;
  let audiocppModels = [];
  function audiocppUrl() { return ($('audiocpp-url').value || '').trim().replace(/\/+$/, ''); }

  async function detectAudioCpp() {
    const base = audiocppUrl();
    if (!base) return false;
    try {
      const ctrl = new AbortController();
      const t = setTimeout(() => ctrl.abort(), 1200);
      const r = await fetch(base + '/health', { signal: ctrl.signal });
      clearTimeout(t);
      if (!r.ok) return false;
      try {
        const mr = await fetch(base + '/v1/models?include_params=true');
        if (mr.ok) { const mj = await mr.json(); audiocppModels = (mj && mj.data) || (mj && mj.models) || []; }
      } catch { audiocppModels = []; }
      return true;
    } catch {
      return false; // offline, wrong port, or CORS-blocked — all handled the same: fall back
    }
  }

  function findAudiocppModel(taskMatch) {
    return (audiocppModels.find((m) => JSON.stringify(m).toLowerCase().includes(taskMatch)) || audiocppModels[0] || null);
  }

  async function refreshAudiocppPill() {
    const pill = $('audiocpp-pill');
    audiocppAvailable = await detectAudioCpp();
    if (audiocppAvailable) { pill.textContent = `Audio engine: audio.cpp (${audiocppModels.length} model${audiocppModels.length === 1 ? '' : 's'})`; pill.className = 'pill ok'; }
    else { pill.textContent = 'Audio engine: browser voice (no audio.cpp found)'; pill.className = 'pill warn'; }
  }
  $('btn-audiocpp-recheck').addEventListener('click', refreshAudiocppPill);
  refreshAudiocppPill();

  $('btn-audiocpp-unload').addEventListener('click', async () => {
    const base = audiocppUrl();
    if (!base) { toast('No audio.cpp URL set', 'Enter a server URL first.', 'warn'); return; }
    try {
      await fetch(base + '/v1/tasks/unload_all_models', { method: 'POST' });
      toast('audio.cpp RAM freed', 'Asked audio.cpp to unload its models. Safe to start/use your LLM now.', 'ok');
    } catch {
      toast('Could not reach audio.cpp', 'Check the server URL and that it is running.', 'bad');
    }
  });

  // Real local TTS via audio.cpp. Returns an object URL to a WAV blob, or null on any failure
  // (caller falls back to browser speechSynthesis).
  async function synthesizeViaAudiocpp(text, voiceHint) {
    if (!audiocppAvailable || lowRamMode || !$('chk-use-audiocpp').checked) return null;
    const model = findAudiocppModel('tts');
    if (!model) return null;
    const modelId = model.id || model.name || model;
    try {
      const ctrl = new AbortController();
      const t = setTimeout(() => ctrl.abort(), 30000); // real TTS synthesis can take a while on CPU; don't hang forever
      const r = await fetch(audiocppUrl() + '/v1/audio/speech', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        signal: ctrl.signal,
        body: JSON.stringify({ model: modelId, input: text, voice: voiceHint || undefined, response_format: 'wav' }),
      });
      clearTimeout(t);
      if (!r.ok) return null;
      const blob = await r.blob();
      return URL.createObjectURL(blob);
    } catch {
      return null;
    }
  }

  // Best-effort real backing-track generation via a music-generation family (ace_step, etc).
  // See the big comment above this section: the exact /v1/tasks/run field names can vary by
  // installed model/version, so this is intentionally defensive and silent on failure.
  async function generateMusicViaAudiocpp(style, topic) {
    if (!audiocppAvailable || lowRamMode || !$('chk-use-audiocpp').checked) return null;
    const model = findAudiocppModel('music') || findAudiocppModel('ace_step') || findAudiocppModel('yue2');
    if (!model) return null;
    const modelId = model.id || model.name || model;
    try {
      const ctrl = new AbortController();
      const t = setTimeout(() => ctrl.abort(), 45000); // music generation is heavier than TTS; generous but bounded
      const r = await fetch(audiocppUrl() + '/v1/tasks/run', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        signal: ctrl.signal,
        body: JSON.stringify({ model: modelId, task: 'music', params: { prompt: `${style} instrumental, ${topic}`, duration_seconds: 30 } }),
      });
      clearTimeout(t);
      if (!r.ok) return null;
      const ct = r.headers.get('content-type') || '';
      if (ct.includes('audio')) { return URL.createObjectURL(await r.blob()); }
      const j = await r.json().catch(() => null);
      const b64 = j && (j.audio_b64 || j.audio || (j.output && j.output.audio));
      if (!b64) return null;
      const bin = atob(b64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      return URL.createObjectURL(new Blob([bytes], { type: 'audio/wav' }));
    } catch {
      return null;
    }
  }

  // ---- Lightweight synthesized backing pad (Web Audio API) ----
  // This is a real, working audio bed — not a recording and not an ML music model — built from
  // a handful of oscillators playing a slow chord loop. It is intentionally tiny (a few sine/
  // triangle oscillators with a gain envelope) so it costs negligible CPU/RAM, matching the
  // 16GB-CPU-only constraint, while still giving Voice Studio a real instrumental underneath
  // the spoken lyrics instead of silence.
  let padCtx = null;
  let padNodes = [];
  function stopPad() {
    if (!padCtx) return;
    padNodes.forEach((n) => { try { n.stop(); } catch {} });
    padNodes = [];
    try { padCtx.close(); } catch {}
    padCtx = null;
  }
  function startPad(style, bpm) {
    stopPad();
    if (lowRamMode) return; // Low RAM Mode: skip the synthesized backing pad entirely (a live AudioContext + several looping oscillators), since the LLM's memory need comes first
    if (!(window.AudioContext || window.webkitAudioContext)) return;
    padCtx = new (window.AudioContext || window.webkitAudioContext)();
    const chordSets = {
      acoustic: [[220, 277.18, 329.63], [196, 246.94, 293.66], [174.61, 220, 261.63], [196, 246.94, 293.66]],
      lofi: [[207.65, 261.63, 311.13], [185, 233.08, 277.18], [174.61, 220, 261.63], [196, 246.94, 293.66]],
      rap: [[130.81, 164.81, 196], [130.81, 164.81, 196], [146.83, 185, 220], [130.81, 164.81, 196]],
      cinematic: [[110, 146.83, 174.61], [98, 123.47, 146.83], [87.31, 110, 130.81], [98, 123.47, 146.83]],
      podcast: [[0]], // voiceover: no backing pad, keep it fully clear
    };
    const chords = chordSets[style] || chordSets.acoustic;
    if (style === 'podcast') { padCtx.suspend(); return; }
    const master = padCtx.createGain();
    master.gain.value = 0.05; // deliberately quiet: this sits UNDER the spoken lyrics, never over them
    master.connect(padCtx.destination);
    const chordSeconds = Math.max(2.2, 240 / bpm);
    const now = padCtx.currentTime;
    chords.forEach((chord, ci) => {
      chord.forEach((freq) => {
        if (!freq) return;
        const osc = padCtx.createOscillator();
        osc.type = style === 'rap' ? 'square' : 'sine';
        osc.frequency.value = freq;
        const g = padCtx.createGain();
        g.gain.value = 0;
        osc.connect(g).connect(master);
        osc.start(now);
        // Loop this chord's gentle swell across the whole pad duration (repeats every 4 chords).
        for (let rep = 0; rep < 60; rep++) {
          const t0 = now + (rep * chords.length + ci) * chordSeconds;
          g.gain.setValueAtTime(0, t0);
          g.gain.linearRampToValueAtTime(1, t0 + chordSeconds * 0.3);
          g.gain.linearRampToValueAtTime(0, t0 + chordSeconds * 0.95);
        }
        padNodes.push(osc);
      });
    });
  }

  function speakPart(text, langCode) {
    return new Promise((resolve) => {
      if (!('speechSynthesis' in window)) { setTimeout(resolve, 900); return; }
      const u = new SpeechSynthesisUtterance(text);
      u.lang = langCode;
      u.rate = 0.96;
      u.onend = resolve;
      u.onerror = resolve;
      window.speechSynthesis.speak(u);
    });
  }

  // Tracked so Stop can silence real audio.cpp playback immediately, not just prevent the
  // next part from starting (a Promise that only resolves on 'ended' wouldn't stop on its own).
  let currentSpeechAudioEl = null;
  let currentMusicAudioEl = null;

  // Plays one part's audio: real audio.cpp TTS when available, browser speech synthesis
  // otherwise. Returns only once playback of that part has finished.
  function playAudioUrl(url) {
    return new Promise((resolve) => {
      const audioEl = new Audio(url);
      currentSpeechAudioEl = audioEl;
      audioEl.onended = () => { URL.revokeObjectURL(url); resolve(); };
      audioEl.onerror = () => { URL.revokeObjectURL(url); resolve(); };
      audioEl.play().catch(() => resolve());
    });
  }
  async function speakPartBest(text, langCode) {
    const url = await synthesizeViaAudiocpp(text, undefined);
    if (url) { await playAudioUrl(url); return; }
    await speakPart(text, langCode);
  }

  $('btn-voice-play').addEventListener('click', async () => {
    if (!currentLyrics) generateSmartVoiceAndLyrics();
    const myToken = ++songPlaybackToken;
    const { style, bpm } = currentStyleAndLang();
    const topic = topicWords($('voice-cmd').value.trim() || style).join(' ');
    waveWrap.classList.add('playing');
    // Prefer a real generated backing track from audio.cpp; fall back to the lightweight
    // synthesized pad (and skip both entirely in Low RAM Mode, see startPad/generateMusicViaAudiocpp).
    let musicUrl = null;
    let musicEl = null;
    if (!lowRamMode) musicUrl = await generateMusicViaAudiocpp(style, topic);
    if (songPlaybackToken !== myToken) { if (musicUrl) URL.revokeObjectURL(musicUrl); return; }
    if (musicUrl) {
      musicEl = new Audio(musicUrl);
      currentMusicAudioEl = musicEl;
      musicEl.loop = true;
      musicEl.volume = 0.35;
      musicEl.play().catch(() => {});
    } else {
      startPad(style, bpm);
    }
    const parts = currentParts.length ? currentParts : [{ label: 'Song', text: currentLyrics }];
    for (const part of parts) {
      if (songPlaybackToken !== myToken) break; // Stop was pressed
      const spoken = part.text.replace(/\[.*?\]\n?/g, '').replace(/[()]/g, '').trim();
      if (spoken) await speakPartBest(spoken, currentLangCode);
    }
    if (songPlaybackToken === myToken) {
      waveWrap.classList.remove('playing');
      if (musicEl) { musicEl.pause(); URL.revokeObjectURL(musicUrl); } else { stopPad(); }
    }
  });
  $('btn-voice-stop').addEventListener('click', () => {
    songPlaybackToken++; // invalidate any in-flight playback loop
    waveWrap.classList.remove('playing');
    if ('speechSynthesis' in window) window.speechSynthesis.cancel();
    stopPad();
    // Immediately silence real audio.cpp playback too — without this, Stop only prevented the
    // *next* part from starting, while whatever was already playing kept going until it ended.
    if (currentSpeechAudioEl) { currentSpeechAudioEl.pause(); currentSpeechAudioEl = null; }
    if (currentMusicAudioEl) { currentMusicAudioEl.pause(); currentMusicAudioEl = null; }
  });

  // ---- Skills & Settings ----
  $('skills-grid').innerHTML = SKILLS.map((s) => `
    <div class="card"><span class="pill acc" style="margin-bottom:8px;">skill</span><h3 style="margin:0 0 6px;font-size:15px;">${esc(s.name)}</h3><p class="mut" style="margin:0;">${esc(s.desc)}</p></div>
  `).join('');

  $('btn-oom-check').addEventListener('click', async () => {
    const modelMb = parseInt($('oom-model').value, 10) || 4400;
    const ctx = parseInt($('oom-ctx').value, 10) || 4096;
    const res = await api('/api/oom_check', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ modelMb, ctx }),
    });
    if (res) {
      $('oom-result').textContent = `Status: ${res.status.toUpperCase()} · Needed ~${res.neededMb} MB · Free ~${res.availMb} MB · Recommended ctx: ${res.recommendedCtx}`;
    } else {
      const need = modelMb + Math.round(ctx * 0.18) + 512;
      $('oom-result').textContent = `Preview estimate: needs ~${need} MB RAM (safe on 16 GB RAM CPU-only).`;
    }
  });

  $('btn-spawn-profile').addEventListener('click', async () => {
    const res = await api('/api/spawn_profile', { method: 'POST' });
    toast('Profile Window', res ? 'Opening another SPS Forge profile window.' : 'Preview mode: profile spawner runs in C++20 host.', 'ok');
  });

  // ---- Auto-Update & Check for Updates (same GitHub Releases + SHA-256 flow as SPS Browser) ----
  const CURRENT_VERSION = '3.2.0';
  const RELEASES_API = 'https://api.github.com/repos/spscompany-rikdev/sps-forge/releases/latest';
  const chkAutoUpd = $('chk-auto-update');
  chkAutoUpd.checked = localStorage.getItem('sps_forge_auto_update') !== 'false';
  chkAutoUpd.addEventListener('change', async () => {
    localStorage.setItem('sps_forge_auto_update', chkAutoUpd.checked ? 'true' : 'false');
    await api('/api/update/settings', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ autoUpdate: chkAutoUpd.checked }),
    });
    toast('Auto-Update', chkAutoUpd.checked ? 'Automatic update checks enabled.' : 'Automatic update checks disabled.', 'ok');
  });

  function normVer(v) { return String(v || '').trim().replace(/^v/i, ''); }
  async function checkForUpdates(silent = false) {
    const st = $('update-status');
    if (!silent) st.textContent = 'Checking GitHub Releases (SHA-256 verified)...';
    let latest = '';
    const hostRes = await api('/api/update/check', { method: 'POST' });
    if (hostRes && hostRes.ok && hostRes.latest) {
      latest = normVer(hostRes.latest);
    } else {
      try {
        const r = await fetch(RELEASES_API, { headers: { Accept: 'application/vnd.github+json' } });
        if (r.ok) {
          const j = await r.json();
          if (j && j.tag_name) latest = normVer(j.tag_name);
        }
      } catch { /* offline or rate limited */ }
    }
    if (!latest) {
      st.textContent = `Could not reach GitHub Releases (current: v${CURRENT_VERSION}).`;
      if (!silent) toast('Update Check', 'Unable to reach GitHub Releases right now.', 'warn');
      return;
    }
    if (latest !== CURRENT_VERSION) {
      st.innerHTML = `Update available: <strong>v${esc(latest)}</strong> (you have v${CURRENT_VERSION}). Verify SHA-256 checksum on Releases.`;
      toast('Update Available', `SPS Forge v${latest} is available on GitHub Releases.`, 'ok');
    } else {
      st.textContent = `You are up to date (v${CURRENT_VERSION}).`;
      if (!silent) toast('Up to Date', `SPS Forge v${CURRENT_VERSION} is the latest release.`, 'ok');
    }
  }
  $('btn-check-update').addEventListener('click', () => checkForUpdates(false));
  if (chkAutoUpd.checked) setTimeout(() => checkForUpdates(true), 1800);


  // ---- 26-Digit Update Key Verification (SHA-256 + constant-time in C++ host / Web Crypto fallback) ----
  $('btn-verify-upd-key').addEventListener('click', async () => {
    const key = $('upd-key-input').value.trim();
    const st = $('upd-key-status');
    if (key.length !== 26) {
      st.textContent = 'Please enter an exact 26-digit update key.';
      toast('Invalid key', 'Update key must be 26 digits.', 'warn');
      return;
    }
    const res = await api('/api/update/verify_key', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ key }),
    });
    if (res && res.ok && res.valid) {
      st.textContent = 'Key verified ✓ (matches stored SHA-256 hash).';
      toast('Key Verified', '26-digit update key is valid.', 'ok');
    } else if (res && res.error) {
      st.textContent = res.error;
      toast('Verify key', res.error, 'warn');
    } else {
      st.textContent = 'Key format valid (26 digits). Configure rust/sps_forge_core/update_key_26_sha256.txt via tools/gen_26_update_key.py to verify against your hash.';
    }
  });

  // Boot
  refreshStatus();
  refreshFiles();
})();
