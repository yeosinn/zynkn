// ZynkN Landing — lightweight starfield + interactive browser mockup + copy snippet
(function () {
  // Subtle starfield canvas (respects prefers-reduced-motion)
  const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const canvas = document.getElementById('starfield');
  if (canvas && !reduceMotion) {
    const ctx = canvas.getContext('2d');
    let w = 0;
    let h = 0;
    const stars = [];

    function resize() {
      w = canvas.width = window.innerWidth;
      h = canvas.height = window.innerHeight;
      stars.length = 0;
      const count = Math.min(90, Math.floor((w * h) / 18000));
      for (let i = 0; i < count; i++) {
        stars.push({
          x: Math.random() * w,
          y: Math.random() * h,
          r: Math.random() * 1.2 + 0.3,
          a: Math.random() * 0.45 + 0.12,
          s: Math.random() * 0.008 + 0.002,
          p: Math.random() * Math.PI * 2,
        });
      }
    }

    function draw(t) {
      ctx.clearRect(0, 0, w, h);
      for (const st of stars) {
        const alpha = st.a * (0.65 + 0.35 * Math.sin(t * st.s + st.p));
        ctx.fillStyle = `rgba(220, 228, 255, ${alpha.toFixed(3)})`;
        ctx.beginPath();
        ctx.arc(st.x, st.y, st.r, 0, Math.PI * 2);
        ctx.fill();
      }
      requestAnimationFrame(draw);
    }

    window.addEventListener('resize', resize);
    resize();
    requestAnimationFrame(draw);
  }

  // Interactive browser mockup controls
  const groupBtn = document.getElementById('mk-group-btn');
  const groupTabs = document.getElementById('mk-group-tabs');
  const groupLabel = document.getElementById('mk-group-label');
  const ramPill = document.getElementById('mk-ram-pill');
  const splitBtn = document.getElementById('mk-split-btn');
  const paneB = document.getElementById('mk-pane-b');
  const panes = document.getElementById('mk-panes');
  const themeBtn = document.getElementById('mk-theme-btn');
  const stage = document.querySelector('.mk-stage');
  const trBtn = document.getElementById('mk-tr-btn');
  const paneTitle = document.getElementById('mk-pane-title');
  const paneDesc = document.getElementById('mk-pane-desc');

  let collapsed = false;
  let splitOn = false;
  let lightOn = false;
  let translated = false;

  function updateRam() {
    if (!ramPill) return;
    if (collapsed) {
      ramPill.textContent = splitOn ? '148 MB · 2 vivas · 2z' : '96 MB · 1 viva · 3z';
    } else {
      ramPill.textContent = splitOn ? '234 MB · 4 vivas · 1z' : '198 MB · 3 vivas · 1z';
    }
  }

  groupBtn?.addEventListener('click', () => {
    collapsed = !collapsed;
    if (groupTabs) groupTabs.style.display = collapsed ? 'none' : 'flex';
    if (groupLabel) groupLabel.textContent = collapsed ? 'ZynkN Core · 2z' : 'ZynkN Core · 2';
    updateRam();
  });

  splitBtn?.addEventListener('click', () => {
    splitOn = !splitOn;
    splitBtn.classList.toggle('on', splitOn);
    if (paneB) paneB.hidden = !splitOn;
    panes?.classList.toggle('split', splitOn);
    updateRam();
  });

  themeBtn?.addEventListener('click', () => {
    lightOn = !lightOn;
    themeBtn.classList.toggle('on', lightOn);
    stage?.classList.toggle('light', lightOn);
  });

  trBtn?.addEventListener('click', () => {
    translated = !translated;
    trBtn.classList.toggle('on', translated);
    if (paneTitle && paneDesc) {
      if (translated) {
        paneTitle.textContent = 'Try the controls above (EN)';
        paneDesc.innerHTML = 'Click <strong>ZynkN Core</strong> to sleep tabs and drop RAM, toggle <strong>split view</strong>, switch <strong>web theme</strong> or click <strong>文A</strong> to restore.';
      } else {
        paneTitle.textContent = 'Prueba los controles de arriba';
        paneDesc.innerHTML = 'Pulsa el grupo <strong>ZynkN Core</strong> para dormir pestañas y bajar la RAM, activa la <strong>pantalla dividida</strong>, cambia el <strong>tema web</strong> o pulsa <strong>文A</strong> para traducir.';
      }
    }
  });

  // One-click copy for extension manifest.json
  const copyBtn = document.getElementById('copy-manifest');
  const manifestCode = document.getElementById('manifest-code');
  copyBtn?.addEventListener('click', async () => {
    if (!manifestCode) return;
    try {
      await navigator.clipboard.writeText(manifestCode.textContent || '');
      const prev = copyBtn.textContent;
      copyBtn.textContent = 'Copiado ✓';
      setTimeout(() => { copyBtn.textContent = prev; }, 1600);
    } catch {
      copyBtn.textContent = 'Ctrl+C';
    }
  });

  // Opportunistically read latest.json when hosted alongside the Sync API
  fetch('/v1/updates/latest.json', { cache: 'no-store' })
    .then((r) => (r.ok ? r.json() : null))
    .then((data) => {
      if (!data || !data.version) return;
      const lbl = document.getElementById('download-label');
      const btn = document.getElementById('download-btn');
      const meta = document.getElementById('release-meta');
      if (lbl) lbl.textContent = `Descargar v${data.version} (Windows)`;
      if (btn && data.url) btn.setAttribute('href', data.url);
      if (meta && data.sha256) {
        meta.textContent = `Windows 10/11 x64 · SHA-256: ${String(data.sha256).slice(0, 12)}… · Sin telemetría`;
      }
    })
    .catch(() => {});
})();
