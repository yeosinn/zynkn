//! Native zero-extension Reader Mode injector (`Ctrl+Alt+R`).
//! Extracts the primary article in memory and mounts it inside an isolated Shadow DOM overlay
//! with Serif/Sans toggle, font scaling, and Midnight/Sepia/Daylight themes.

/// Returns JavaScript that toggles the ZynkN Reader Mode Shadow DOM overlay on the active page.
pub fn build_reader_mode_toggle_js() -> &'static str {
    r##"(function () {
  var HOST_ID = '__zynkn_reader_host__';
  var existing = document.getElementById(HOST_ID);
  if (existing) {
    existing.remove();
    document.documentElement.style.overflow = existing.dataset.prevOverflow || '';
    return 'closed';
  }

  function pickArticle() {
    var art = document.querySelector('article, [role="main"], main');
    if (art && (art.innerText || '').trim().length > 250) return art;
    var best = null, bestScore = 0;
    document.querySelectorAll('div, section').forEach(function (el) {
      var ps = el.querySelectorAll(':scope > p');
      if (ps.length < 2) return;
      var len = 0;
      for (var i = 0; i < ps.length; i++) len += (ps[i].innerText || '').length;
      if (len > bestScore) { bestScore = len; best = el; }
    });
    return best || document.body;
  }

  var src = pickArticle();
  if (!src) return 'empty';
  var clone = src.cloneNode(true);
  clone.querySelectorAll('script, style, noscript, iframe, nav, aside, footer, form, button, svg, [aria-hidden="true"], .ad, .ads, .advertisement, .cookie, .banner, .popup').forEach(function (n) {
    n.remove();
  });

  var titleEl = document.querySelector('h1') || document.querySelector('title');
  var title = titleEl ? (titleEl.textContent || document.title).trim() : document.title;
  var metaTime = '';
  var textLen = (clone.innerText || '').trim().split(/\s+/).filter(Boolean).length;
  var mins = Math.max(1, Math.round(textLen / 220));
  metaTime = mins + ' min de lectura · ' + location.hostname.replace(/^www\./, '');

  var blocks = [];
  clone.querySelectorAll('h1, h2, h3, p, blockquote, pre, li').forEach(function (el) {
    var tag = el.tagName.toLowerCase();
    var txt = (el.textContent || '').trim();
    if (!txt || (tag === 'p' && txt.length < 25)) return;
    if (tag === 'h1' && txt === title) return;
    var safe = txt.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
    blocks.push('<' + tag + '>' + safe + '</' + tag + '>');
  });
  if (blocks.length === 0) {
    var fallback = (clone.innerText || '').trim().split(/\n{2,}/).filter(function (x) { return x.trim().length > 20; });
    blocks = fallback.map(function (p) {
      return '<p>' + p.trim().replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;') + '</p>';
    });
  }

  var host = document.createElement('div');
  host.id = HOST_ID;
  host.dataset.prevOverflow = document.documentElement.style.overflow || '';
  host.style.cssText = 'position:fixed;inset:0;z-index:2147483647;';
  var shadow = host.attachShadow({ mode: 'open' });

  var state = { theme: 'midnight', font: 'sans', size: 18 };
  var themes = {
    midnight: { bg: '#0E0F14', card: '#14161E', fg: '#E6E9F2', mut: '#94A3B8', acc: '#8B7CFF', brd: 'rgba(255,255,255,.10)' },
    sepia:    { bg: '#F4ECD8', card: '#FAF3E3', fg: '#3E3326', mut: '#786852', acc: '#A35D28', brd: 'rgba(62,51,38,.16)' },
    daylight: { bg: '#F6F8FC', card: '#FFFFFF', fg: '#141925', mut: '#5A657A', acc: '#4F46E5', brd: 'rgba(20,25,37,.12)' }
  };

  function render() {
    var t = themes[state.theme];
    var ff = state.font === 'serif' ? 'Georgia, "Times New Roman", serif' : 'system-ui, -apple-system, "Segoe UI", sans-serif';
    var safeTitle = title.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
    shadow.innerHTML =
      '<style>' +
      ':host{all:initial;font-family:' + ff + ';}' +
      '.wrap{position:fixed;inset:0;overflow:auto;background:' + t.bg + ';color:' + t.fg + ';padding:0 18px 72px;}' +
      '.bar{position:sticky;top:0;z-index:5;max-width:740px;margin:0 auto 24px;padding:12px 16px;background:' + t.card + ';border:1px solid ' + t.brd + ';border-top:0;border-radius:0 0 14px 14px;display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;box-shadow:0 8px 28px rgba(0,0,0,.18);}' +
      '.grp{display:flex;align-items:center;gap:6px;}' +
      'button{font:600 12px system-ui,sans-serif;padding:5px 10px;border-radius:8px;border:1px solid ' + t.brd + ';background:transparent;color:' + t.fg + ';cursor:pointer;}' +
      'button.on{background:' + t.acc + ';border-color:' + t.acc + ';color:#fff;}' +
      'main{max-width:700px;margin:0 auto;font-size:' + state.size + 'px;line-height:1.78;}' +
      'h1.t{font-size:1.85em;line-height:1.22;margin:8px 0 6px;letter-spacing:-0.02em;}' +
      '.meta{font:500 13px system-ui,sans-serif;color:' + t.mut + ';margin-bottom:26px;}' +
      'h2{font-size:1.35em;margin:1.5em 0 .5em;}h3{font-size:1.15em;margin:1.2em 0 .4em;}' +
      'p,li{margin:0 0 1.05em;}blockquote{margin:1.2em 0;padding:10px 16px;border-left:3px solid ' + t.acc + ';background:' + t.card + ';border-radius:0 8px 8px 0;color:' + t.mut + ';}' +
      'pre{overflow:auto;padding:14px;border-radius:10px;background:' + t.card + ';border:1px solid ' + t.brd + ';font-size:.82em;}' +
      '</style>' +
      '<div class="wrap">' +
      '<div class="bar">' +
      '<div class="grp"><strong style="font:700 12px system-ui,sans-serif;color:' + t.acc + '">Modo Lectura</strong>' +
      '<button data-th="midnight" class="' + (state.theme==='midnight'?'on':'') + '">Midnight</button>' +
      '<button data-th="sepia" class="' + (state.theme==='sepia'?'on':'') + '">Sepia</button>' +
      '<button data-th="daylight" class="' + (state.theme==='daylight'?'on':'') + '">Daylight</button></div>' +
      '<div class="grp">' +
      '<button data-font="toggle">' + (state.font==='serif'?'Serif':'Sans') + '</button>' +
      '<button data-sz="-2">A-</button><button data-sz="2">A+</button>' +
      '<button data-close="1">Cerrar</button></div></div>' +
      '<main><h1 class="t">' + safeTitle + '</h1><div class="meta">' + metaTime + '</div>' + blocks.join('') + '</main></div>';
    shadow.querySelectorAll('[data-th]').forEach(function (b) {
      b.onclick = function () { state.theme = b.dataset.th; render(); };
    });
    var fb = shadow.querySelector('[data-font]');
    if (fb) fb.onclick = function () { state.font = state.font === 'serif' ? 'sans' : 'serif'; render(); };
    shadow.querySelectorAll('[data-sz]').forEach(function (b) {
      b.onclick = function () { state.size = Math.max(14, Math.min(28, state.size + Number(b.dataset.sz))); render(); };
    });
    var cb = shadow.querySelector('[data-close]');
    if (cb) cb.onclick = function () { host.remove(); document.documentElement.style.overflow = host.dataset.prevOverflow || ''; };
  }

  render();
  document.documentElement.style.overflow = 'hidden';
  document.documentElement.appendChild(host);
  return 'opened';
})()"##
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_mode_script_uses_shadow_dom_and_escapes_html() {
        let js = build_reader_mode_toggle_js();
        assert!(js.contains("attachShadow"));
        assert!(js.contains("replace(/&/g, '&amp;')"));
        assert!(js.contains("midnight") && js.contains("sepia") && js.contains("daylight"));
    }
}
