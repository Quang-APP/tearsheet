// What looks for the picture inside a page. Put there only when something is being saved.
(() => {
  if (window.__tearsheet) return;
  const LEAST = 48;
  const box = e => { const r = e.getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height }; };
  const over = (a, b) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));
  const full = u => { try { return new URL(u, document.baseURI).href; } catch { return ''; } };
  const back = e => { const m = /url\((["']?)(.*?)\1\)/.exec(getComputedStyle(e).backgroundImage || ''); return m && !m[2].startsWith('data:image/svg') ? full(m[2]) : ''; };
  const kind = e => { const t = e.tagName.toLowerCase(); return t === 'img' || t === 'video' || t === 'canvas' ? t : t === 'image' ? 'svg' : back(e) ? 'back' : ''; };
  const large = e => { const b = box(e); return b.w >= LEAST && b.h >= LEAST; };

  // Every address of this picture that the page itself names, largest first.
  function addresses(e, k) {
    const all = new Map(), add = (u, w) => { u = full(u); if (/^(https?|data|blob):/.test(u) && (all.get(u) || 0) < w) all.set(u, w); };
    const shown = Math.max(1, box(e).w);
    const set = s => { for (const m of (s || '').matchAll(/(\S*[^,\s])(?:\s+([\d.]+)([wx]))?\s*(?:,|$)/g)) add(m[1], m[3] === 'w' ? +m[2] : shown * (+m[2] || 1)); };
    if (k === 'back') add(back(e), shown);
    if (k === 'svg') add(e.href?.baseVal || e.getAttribute('href') || '', shown);
    if (k === 'img') {
      set(e.getAttribute('srcset')); set(e.dataset.srcset);
      e.closest('picture')?.querySelectorAll('source').forEach(s => { if (!s.media || matchMedia(s.media).matches) set(s.srcset); });
      add(e.currentSrc || e.src, e.naturalWidth || shown);
      for (const a of ['src', 'original', 'full', 'fullsrc', 'fullUrl', 'large', 'large_image', 'largeImage', 'zoomImage', 'zoom', 'hires', 'highres', 'origFile']) if (/^(https?:|\/)/.test(e.dataset[a] || '')) add(e.dataset[a], (e.naturalWidth || shown) + 1);
    }
    // A link that leads straight to a picture file is the large version.
    const a = e.closest('a[href]');
    if (a && /\.(jpe?g|png|webp|gif|avif)$/i.test(new URL(a.href, document.baseURI).pathname)) add(a.href, 1e9);
    return [...all].sort((a, b) => b[1] - a[1]).map(x => x[0]);
  }

  const first = (...q) => { for (const s of q) { const e = document.querySelector(s); const t = (e?.content || e?.textContent || '').trim(); if (t) return t; } return ''; };
  function author(e) {
    const near = e?.closest('article, [data-testid="tweet"], [data-test-id="pin"], [role="dialog"]') || document;
    for (const s of ['[data-testid="User-Name"] span', '[data-hook="user_link"]', '.project-author-name', '[data-test-id="creator-profile-name"]', '[rel="author"]', '[itemprop="author"] [itemprop="name"]', '[itemprop="creator"]']) { const t = near.querySelector(s)?.textContent?.trim(); if (t && t.length < 80) return t; }
    for (const s of document.querySelectorAll('script[type="application/ld+json"]')) {
      try { for (const d of [JSON.parse(s.textContent)].flat().flatMap(d => d['@graph'] || [d])) { const a = [d.creator || d.author].flat()[0]; const n = typeof a === 'string' ? a : a?.name; if (n && n.length < 80 && !/^http/.test(n)) return n; } } catch { /* not for us */ }
    }
    const t = first('meta[name="author"]', 'meta[property="article:author"]');
    return /^http/.test(t) || t.length > 80 ? '' : t;
  }
  function about(e, k) {
    let page = location.href.split('#')[0], title = document.title.replace(/^\(\d+\+?\)\s*/, '').trim();
    if (k === 'video') {
      const s = Math.floor(e.currentTime || 0), host = location.hostname.replace(/^(www|m|music)\./, '');
      const id = host === 'youtube.com' ? new URLSearchParams(location.search).get('v') || /^\/(?:shorts|live|embed)\/([\w-]+)/.exec(location.pathname)?.[1] : host === 'youtube-nocookie.com' ? /^\/embed\/([\w-]+)/.exec(location.pathname)?.[1] : '';
      if (id) return { title: title.replace(/ - YouTube$/, ''), artist: first('ytd-watch-metadata ytd-channel-name a', '#owner ytd-channel-name a', 'ytd-channel-name a', '[itemprop="author"] [itemprop="name"]'), source: `https://www.youtube.com/watch?v=${id}&t=${s}s`, seconds: s };
      return { title, artist: author(e), source: page, seconds: s };
    }
    // In a list of works, the link around the picture leads to its own page.
    const a = e?.closest('a[href]');
    if (a && /^https?:/.test(a.href) && new URL(a.href).hostname === location.hostname && !/\.(jpe?g|png|webp|gif|avif)$/i.test(new URL(a.href).pathname)) page = a.href.split('#')[0];
    const own = (e?.getAttribute('alt') || e?.getAttribute('aria-label') || e?.closest('figure')?.querySelector('figcaption')?.textContent || e?.title || '').replace(/\s+/g, ' ').trim();
    if (own.length > 3 && !/^(image|photo|picture|thumbnail|img|untitled)$/i.test(own)) title = own.slice(0, 160);
    return { title, artist: author(e), source: page };
  }

  async function describe(e, sure) {
    const k = kind(e), b = box(e), r = { sure, kind: k, page: location.href, about: about(e, k), rect: { ...b, view: innerWidth } };
    // Only what is on the screen can be cut out of it.
    r.rect.w = Math.min(b.x + b.w, innerWidth) - Math.max(b.x, 0); r.rect.h = Math.min(b.y + b.h, innerHeight) - Math.max(b.y, 0); r.rect.x = Math.max(b.x, 0); r.rect.y = Math.max(b.y, 0);
    last = { e, b };
    if (k === 'video' || k === 'canvas') {
      const w = e.videoWidth || e.width, h = e.videoHeight || e.height;
      try { const c = document.createElement('canvas'); c.width = w; c.height = h; c.getContext('2d').drawImage(e, 0, 0, w, h); r.data = c.toDataURL('image/jpeg', 0.95); if (r.data.length < 100) delete r.data; } catch { /* protected: the screen will do */ }
      return r;
    }
    r.urls = addresses(e, k);
    r.least = e.naturalWidth || 0;
    const blob = r.urls.findIndex(u => u.startsWith('blob:'));
    if (blob >= 0) { try { const b = await (await fetch(r.urls[blob])).blob(); r.data = await new Promise((y, n) => { const f = new FileReader(); f.onload = () => y(f.result); f.onerror = n; f.readAsDataURL(b); }); } catch { /* next one */ } r.urls = r.urls.filter(u => !u.startsWith('blob:')); }
    return r;
  }
  // The picture under an element, also when something see-through lies on top of it.
  function under(e) {
    const b = box(e);
    for (let p = e, n = 0; p && n < 8; p = p.parentElement || p.getRootNode?.().host, n++) {
      const all = [p, ...p.querySelectorAll?.('img, video, canvas, image, [style*="background"]') || []].filter(x => kind(x) && large(x) && over(box(x), b) > b.w * b.h * 0.5);
      if (all.length) return all.sort((x, y) => (kind(x) === 'back') - (kind(y) === 'back') || over(box(y), b) - over(box(x), b))[0];
    }
    return null;
  }
  function find(url) {
    if (url) { const e = [...document.querySelectorAll('img, video, image')].find(e => [e.currentSrc, e.src, e.href?.baseVal].includes(url)); return e ? describe(e, 3) : null; }
    let e = [...document.querySelectorAll(':hover')].pop();
    while (e?.shadowRoot) { const i = [...e.shadowRoot.querySelectorAll(':hover')].pop(); if (!i) break; e = i; }
    if (e && /^i?frame$/i.test(e.tagName)) return { frame: true };
    const hit = e && under(e);
    if (hit) return describe(hit, 2);
    if (window !== top) return null;
    // Nothing under the pointer: the one picture or video that the page is about.
    const big = [...document.querySelectorAll('video, img')].filter(large).map(e => ({ e, a: over(box(e), { x: 0, y: 0, w: innerWidth, h: innerHeight }) })).sort((a, b) => b.a - a.a);
    return big[0] && big[0].a > innerWidth * innerHeight * 0.22 && (!big[1] || big[1].a < big[0].a * 0.6) ? describe(big[0].e, 1) : null;
  }

  // ---- what the person sees ----
  let root, last, card, timer;
  const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const VI = { 'Saving…': 'Đang lưu…', Saved: 'Đã lưu', 'Already in your library': 'Đã có trong kho', 'Not saved': 'Chưa lưu được', 'Your first picture': 'Tấm đầu tiên của bạn', 'pictures in Tearsheet': 'ảnh trong Tearsheet', Undo: 'Hoàn tác', 'Taken out again': 'Đã bỏ ra', 'Click a picture, or drag over an area. Esc to stop': 'Bấm vào một ảnh, hoặc kéo chọn một vùng. Esc để thôi',
    'Tearsheet did not answer. Open the app, then Settings, Connect Chrome.': 'Tearsheet không trả lời. Mở app, vào Cài đặt, bấm Nối với Chrome.', 'This picture could not be read': 'Không đọc được ảnh này', 'This picture is too small': 'Ảnh này quá nhỏ', 'The site did not give the picture': 'Trang này không cho lấy ảnh' };
  let vi = false;
  const tr = t => (vi && VI[t]) || t;
  // While something fills the screen, only what lies inside it can be seen.
  const home = () => { const f = document.fullscreenElement; return f && !/^(video|img|canvas|iframe)$/i.test(f.tagName) ? f : document.documentElement; };
  function stage() {
    if (root?.host.isConnected) { if (root.host.parentNode !== home()) home().append(root.host); return root; }
    const h = document.createElement('tearsheet-ui');
    h.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none';
    root = h.attachShadow({ mode: 'closed' });
    const s = new CSSStyleSheet();
    s.replaceSync(`*{box-sizing:border-box;font:500 13px/1.35 system-ui,sans-serif}
.card{position:fixed;right:20px;bottom:20px;display:flex;align-items:center;gap:12px;max-width:340px;min-height:60px;padding:8px 16px 8px 8px;border-radius:16px;background:#1e1e1e;color:#ecece9;box-shadow:0 8px 30px #0006,0 0 0 1px #ffffff14;pointer-events:auto}
.card img,.card i{width:44px;height:44px;border-radius:9px;object-fit:cover;background:#333;flex:none}
.card b{font-weight:600;display:block}.card span{color:#a3a39f;font-size:12px}
button{all:unset;cursor:pointer;padding:6px 10px;margin-left:auto;border-radius:9px;color:#ecece9;font-weight:600;white-space:nowrap}button:hover,button:focus-visible{background:#ffffff1f}
.busy i{background:linear-gradient(100deg,#333 30%,#555 50%,#333 70%) 0 0/300% 100%;animation:w 1.1s linear infinite}@keyframes w{from{background-position:150% 0}to{background-position:0 0}}
.fly{position:fixed;border-radius:12px;box-shadow:0 0 0 3px #f3f0e9,0 10px 40px #0007;object-fit:cover}
.pick{position:fixed;inset:0;pointer-events:auto;cursor:crosshair;background:#0000}
.mark{position:fixed;border-radius:8px;box-shadow:0 0 0 3px #f3f0e9,0 0 0 9999px #0007;transition:all .16s cubic-bezier(.2,.8,.2,1);pointer-events:none;opacity:0}
.mark.on{opacity:1}.mark.now{transition:none}
.tip{position:fixed;left:50%;top:20px;transform:translateX(-50%);padding:9px 16px;border-radius:999px;background:#1e1e1e;color:#ecece9;box-shadow:0 6px 24px #0006}
@media (prefers-reduced-motion:reduce){*{animation:none!important;transition:none!important}}`);
    root.adoptedStyleSheets = [s];
    home().append(h);
    return root;
  }
  const make = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
  function say(m) {
    vi = m.lang === 'vi';
    const r = stage();
    clearTimeout(timer);
    const old = card;
    card = make('div', 'card' + (m.state === 'busy' ? ' busy' : ''));
    card.setAttribute('role', 'status');
    let pic = make('i');
    if (m.thumb) { pic = make('img'); pic.src = m.thumb; }
    const text = make('div');
    text.append(make('b', '', tr({ busy: 'Saving…', saved: 'Saved', twice: 'Already in your library', bad: 'Not saved' }[m.state])));
    const line = m.state === 'saved' ? (m.count === 1 ? tr('Your first picture') : `${m.count} ${tr('pictures in Tearsheet')}`) : m.text && tr(m.text);
    if (line) text.append(make('span', '', line));
    card.append(...(m.state === 'bad' ? [] : [pic]), text);
    if (m.state === 'bad') card.style.paddingLeft = '16px';
    if (m.state === 'saved') {
      const b = make('button', '', tr('Undo'));
      b.onclick = async () => { b.disabled = true; const a = await chrome.runtime.sendMessage({ op: 'undo', id: m.id }).catch(() => null); if (a?.ok) { text.querySelector('b').textContent = tr('Taken out again'); text.querySelector('span')?.remove(); b.remove(); } };
      card.append(b);
    }
    r.append(card);
    if (old?.isConnected) old.remove(); else if (!calm()) card.animate([{ transform: 'translateY(16px) scale(.97)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 260, easing: 'cubic-bezier(.2,.8,.2,1)' });
    // The picture itself goes to the card.
    if ((m.state === 'saved' || m.state === 'twice') && m.thumb && last && !calm()) {
      const f = make('img', 'fly'), a = last.b, to = box(pic);
      f.src = m.thumb;
      f.style.cssText = `left:${a.x}px;top:${a.y}px;width:${a.w}px;height:${a.h}px`;
      r.append(f);
      pic.style.opacity = 0;
      f.animate([{ transform: 'none', opacity: 0 }, { transform: 'scale(.985)', opacity: 1, offset: 0.2 }, { transform: `translate(${to.x - a.x}px,${to.y - a.y}px) scale(${to.w / a.w},${to.h / a.h})`, opacity: 1 }], { duration: 520, easing: 'cubic-bezier(.3,.7,.1,1)' }).onfinish = () => { f.remove(); pic.style.opacity = 1; };
      f.style.transformOrigin = '0 0';
    }
    if (m.state !== 'busy') { const c = card, end = () => { if (c.matches(':hover')) { timer = setTimeout(end, 1000); return; } if (calm()) return c.remove(); c.animate([{ opacity: 1 }, { opacity: 0, transform: 'translateY(8px)' }], { duration: 180, fill: 'forwards' }).onfinish = () => c.remove(); }; timer = setTimeout(end, m.state === 'bad' ? 7000 : 3200); }
  }

  let stop;
  function pick(lang) {
    vi = lang === 'vi';
    if (stop) return stop();
    const r = stage(), pane = make('div', 'pick'), mark = make('div', 'mark'), tip = make('div', 'tip', tr('Click a picture, or drag over an area. Esc to stop'));
    let hit = null, from = null;
    const put = (b, now) => { mark.classList.toggle('now', !!now); mark.classList.toggle('on', !!b); if (b) Object.assign(mark.style, { left: b.x + 'px', top: b.y + 'px', width: b.w + 'px', height: b.h + 'px' }); };
    const at = (x, y) => { pane.style.pointerEvents = 'none'; const l = document.elementsFromPoint(x, y); pane.style.pointerEvents = ''; return l.find(e => kind(e) && kind(e) !== 'back' && large(e)) || l.slice(0, 6).find(e => kind(e) && large(e)) || null; };
    const area = e => ({ x: Math.min(from.x, e.clientX), y: Math.min(from.y, e.clientY), w: Math.abs(e.clientX - from.x), h: Math.abs(e.clientY - from.y) });
    const drags = e => from && Math.hypot(e.clientX - from.x, e.clientY - from.y) > 6;
    pane.onpointermove = e => { if (drags(e)) return put(area(e), true); if (!from) { hit = at(e.clientX, e.clientY); put(hit && box(hit)); } };
    pane.onpointerdown = e => { if (e.button) return stop(); from = { x: e.clientX, y: e.clientY }; pane.setPointerCapture?.(e.pointerId); };
    pane.onpointerup = async e => {
      if (!from) return;
      const a = drags(e) && area(e);
      if (!a) hit = at(e.clientX, e.clientY);
      from = null;
      if (a && a.w > 7 && a.h > 7) { stop(); last = { b: a }; root.host.style.display = 'none'; await new Promise(y => requestAnimationFrame(() => requestAnimationFrame(y))); await chrome.runtime.sendMessage({ op: 'area', area: { ...a, view: innerWidth }, about: about(null, '') }); setTimeout(() => { root.host.style.display = ''; }, 250); }
      else if (hit) { stop(); chrome.runtime.sendMessage({ op: 'found', found: await describe(hit, 3) }); }
    };
    pane.oncontextmenu = e => { e.preventDefault(); stop(); };
    const key = e => { if (e.key === 'Escape') { e.stopPropagation(); e.preventDefault(); stop(); } };
    addEventListener('keydown', key, true);
    stop = () => { removeEventListener('keydown', key, true); pane.remove(); mark.remove(); tip.remove(); stop = null; };
    r.append(mark, pane, tip);
  }
  window.__tearsheet = { find, pick, say, _: { addresses, under, about } };
})();
