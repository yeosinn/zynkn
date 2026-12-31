// ZynkN Landing v4 — live 6-theme switcher, RAM simulator, scroll reveals & latest.json hook
(function () {
  const THEMES = ['midnight', 'oled', 'nord', 'catppuccin', 'cyber', 'daylight'];
  const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  // 1) Live 6-Theme Switcher (persisted in localStorage)
  function applyTheme(name) {
    const t = THEMES.includes(name) ? name : 'midnight';
    document.body.dataset.theme = t;
    document.querySelectorAll('.tpill').forEach(btn => {
      btn.classList.toggle('active', btn.dataset.setTheme === t);
    });
    try { localStorage.setItem('zynkn_web_theme', t); } catch (_) {}
  }
  const qTheme = new URLSearchParams(location.search).get('theme');
  const savedTheme = (() => { try { return localStorage.getItem('zynkn_web_theme'); } catch (_) { return null; } })();
  if (qTheme && THEMES.includes(qTheme)) applyTheme(qTheme);
  else if (savedTheme) applyTheme(savedTheme);

  document.querySelectorAll('.tpill').forEach(btn => {
    btn.addEventListener('click', () => applyTheme(btn.dataset.setTheme));
  });
  document.getElementById('theme-cycle')?.addEventListener('click', () => {
    const cur = document.body.dataset.theme || 'midnight';
    const next = THEMES[(THEMES.indexOf(cur) + 1) % THEMES.length];
    applyTheme(next);
  });

  // 2) Subtle starfield canvas (respects prefers-reduced-motion)
  const canvas = document.getElementById('starfield');
  if (canvas && !reduceMotion) {
    const ctx = canvas.getContext('2d');
    let w = 0, h = 0;
    const stars = [];
    const resize = () => {
      w = canvas.width = window.innerWidth;
      h = canvas.height = window.innerHeight;
      stars.length = 0;
      const count = Math.min(85, Math.floor((w * h) / 18000));
      for (let i = 0; i < count; i++) {
        stars.push({
          x: Math.random() * w, y: Math.random() * h,
          r: Math.random() * 1.15 + 0.3, a: Math.random() * 0.45 + 0.14,
          s: Math.random() * 0.002 + 0.0008, p: Math.random() * Math.PI * 2,
        });
      }
    };
    const draw = t => {
      ctx.clearRect(0, 0, w, h);
      for (const st of stars) {
        ctx.fillStyle = `rgba(220,228,255,${(st.a * (0.65 + 0.35 * Math.sin(t * st.s + st.p))).toFixed(3)})`;
        ctx.beginPath(); ctx.arc(st.x, st.y, st.r, 0, Math.PI * 2); ctx.fill();
      }
      requestAnimationFrame(draw);
    };
    window.addEventListener('resize', resize);
    resize(); requestAnimationFrame(draw);
  }

  // 3) Interactive Groups & Auto-sleep RAM Simulator
  const simGroups = [
    { id: 'dev', name: 'Dev', color: '#8b7cff', asleep: false, tabs: [{ t: 'GitHub', mb: 68 }, { t: 'Rust Docs', mb: 52 }] },
    { id: 'stream', name: 'Streaming', color: '#e06c8a', asleep: false, tabs: [{ t: 'Twitch', mb: 112 }, { t: 'YouTube', mb: 96 }] },
    { id: 'docs', name: 'Docs', color: '#22d3ee', asleep: false, tabs: [{ t: 'MDN', mb: 44 }, { t: 'Figma', mb: 48 }] },
  ];
  const simWrap = document.getElementById('sim-groups');
  const simPill = document.getElementById('sim-ram-pill');
  const simFill = document.getElementById('sim-fill');
  const simTabsMb = document.getElementById('sim-tabs-mb');
  const simSavedMb = document.getElementById('sim-saved-mb');
  const simCounts = document.getElementById('sim-counts');
  const simNote = document.getElementById('sim-note');

  function renderSim() {
    if (!simWrap) return;
    const total = 456;
    let liveMb = 36, liveCnt = 1, sleepCnt = 0;
    simWrap.innerHTML = '';

    const active = document.createElement('span');
    active.className = 'stab active'; active.textContent = 'Inicio';
    simWrap.appendChild(active);

    for (const g of simGroups) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'sgrp' + (g.asleep ? ' asleep' : '');
      btn.style.setProperty('--gc', g.color);
      btn.innerHTML = `<i></i>${g.name} · ${g.asleep ? '0z' : g.tabs.length}`;
      btn.addEventListener('click', () => { g.asleep = !g.asleep; renderSim(); });
      simWrap.appendChild(btn);

      if (!g.asleep) {
        for (const tab of g.tabs) {
          const el = document.createElement('span');
          el.className = 'stab'; el.textContent = tab.t;
          simWrap.appendChild(el);
          liveMb += tab.mb; liveCnt++;
        }
      } else {
        sleepCnt += g.tabs.length;
      }
    }
    const saved = Math.max(0, total - liveMb);
    if (simTabsMb) simTabsMb.textContent = `${liveMb} MB`;
    if (simSavedMb) simSavedMb.textContent = `${saved} MB`;
    if (simCounts) simCounts.textContent = `${liveCnt} / ${sleepCnt}`;
    if (simPill) simPill.textContent = `${liveMb} MB · ${liveCnt} vivas`;
    if (simFill) simFill.style.width = `${Math.max(10, Math.round((liveMb / 500) * 100))}%`;
    if (simNote && saved > 200) {
      simNote.innerHTML = `Has liberado <strong>${saved} MB</strong> cerrando procesos inactivos.`;
    }
  }
  document.getElementById('sim-sleep-all')?.addEventListener('click', () => { simGroups.forEach(g => g.asleep = true); renderSim(); });
  document.getElementById('sim-wake-all')?.addEventListener('click', () => { simGroups.forEach(g => g.asleep = false); renderSim(); });
  renderSim();

  // 4) Scroll reveals
  const revEls = document.querySelectorAll('.reveal');
  if ('IntersectionObserver' in window && !reduceMotion) {
    const io = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (e.isIntersecting) { e.target.classList.add('in'); io.unobserve(e.target); }
      }
    }, { threshold: 0.08 });
    revEls.forEach((el, i) => {
      if (i < 3) el.classList.add('in'); // show hero immediately
      else io.observe(el);
    });
  } else {
    revEls.forEach(el => el.classList.add('in'));
  }

  // 5) One-click copy for manifest.json
  const copyBtn = document.getElementById('copy-manifest');
  const codeEl = document.getElementById('manifest-code');
  copyBtn?.addEventListener('click', async () => {
    if (!codeEl) return;
    try {
      await navigator.clipboard.writeText(codeEl.textContent || '');
      const prev = copyBtn.textContent;
      copyBtn.textContent = 'Copiado';
      setTimeout(() => { copyBtn.textContent = prev; }, 1600);
    } catch {
      copyBtn.textContent = 'Ctrl+C';
    }
  });

  // 6) Dynamic latest release sync from /v1/updates/latest.json
  fetch('/v1/updates/latest.json', { cache: 'no-store' })
    .then(r => (r.ok ? r.json() : null))
    .then(data => {
      if (!data || !data.version) return;
      const lbl = document.getElementById('download-label');
      const btn = document.getElementById('download-btn');
      const btnB = document.getElementById('download-btn-bottom');
      const badge = document.getElementById('hero-badge');
      const meta = document.getElementById('release-meta');
      if (lbl) lbl.textContent = `Descargar v${data.version} (Windows)`;
      if (btn && data.url) btn.setAttribute('href', data.url);
      if (btnB && data.url) btnB.setAttribute('href', data.url);
      if (badge) badge.textContent = `v${data.version} · WebView2 · H.264 / Widevine DRM`;
      if (meta && data.sha256) {
        meta.textContent = `Windows 10/11 x64 · SHA-256: ${String(data.sha256).slice(0, 12)}… · Sin telemetría`;
      }
    })
    .catch(() => {});
})();
