// The part of the extension that is only awake while something is being saved.
const HOST = 'app.tearsheet.host';
const PART = 6 * 1024 * 1024; // bytes in one message; a multiple of 3, so that base64 needs no padding between parts

const run = (tab, frames, func, args = []) => chrome.scripting.executeScript({ target: { tabId: tab.id, ...frames }, func, args });
async function ready(tab) { await chrome.scripting.executeScript({ target: { tabId: tab.id, allFrames: true }, files: ['page.js'] }); }

// The language is the app's: it comes with every answer.
const lang = async () => (await chrome.storage.local.get('lang')).lang || 'en';
async function speak(l) {
  if (!l || l === await lang()) return;
  await chrome.storage.local.set({ lang: l });
  menus();
}
async function menus() {
  const vi = await lang() === 'vi';
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({ id: 'one', title: vi ? 'Lưu ảnh vào Tearsheet' : 'Save picture to Tearsheet', contexts: ['image', 'video'] });
    chrome.contextMenus.create({ id: 'pick', title: vi ? 'Chọn ảnh hoặc một vùng cho Tearsheet' : 'Choose a picture or an area for Tearsheet', contexts: ['page', 'link', 'selection', 'frame'] });
  });
}
chrome.runtime.onInstalled.addListener(() => {
  menus();
  talk({ op: 'hello' }).catch(() => {});
});
chrome.commands.onCommand.addListener((c, tab) => { if (c === 'save') start(tab, false); });
chrome.action.onClicked.addListener(tab => start(tab, true));
chrome.contextMenus.onClicked.addListener((info, tab) => start(tab, info.menuItemId === 'pick', info));
chrome.runtime.onMessage.addListener((m, from, done) => {
  if (from.id !== chrome.runtime.id || !from.tab) return;
  if (m.op === 'found') save(from.tab, m.found, from.frameId);
  else if (m.op === 'area') area(from.tab, m.area, m.about);
  else if (m.op === 'undo') { talk({ op: 'undo', id: m.id }).then(done, e => done({ ok: false, error: String(e.message || e) })); return true; }
  else if (m.op === 'open') talk({ op: 'open' }).catch(() => {});
});

async function start(tab, pick, info) {
  try {
    await ready(tab);
    if (!pick) {
      const all = await run(tab, { allFrames: true }, url => window.__tearsheet.find(url), [info?.srcUrl || '']);
      // The innermost frame under the pointer knows best.
      const hit = all.filter(r => r.result && !r.result.frame).sort((a, b) => (b.result.sure - a.result.sure) || (b.frameId - a.frameId))[0];
      if (hit) return save(tab, hit.result, hit.frameId);
    }
    await run(tab, { frameIds: [0] }, l => window.__tearsheet.pick(l), [await lang()]);
  } catch (e) {
    // Chrome's own pages and the web store let no extension in.
    badge('!');
  }
}
function badge(t) { chrome.action.setBadgeBackgroundColor({ color: t === '!' ? '#c0452f' : '#2f8f4e' }); chrome.action.setBadgeText({ text: t }); setTimeout(() => chrome.action.setBadgeText({ text: '' }), 2500); }
const say = async (tab, frame, m) => run(tab, { frameIds: [frame] }, m => window.__tearsheet?.say(m), [{ ...m, lang: await lang() }]).catch(() => {});

async function save(tab, f, frame = 0) {
  await say(tab, frame, { state: 'busy' });
  try {
    let blob = null;
    if (f.data) blob = await (await fetch(f.data)).blob();
    let best = null;
    for (const url of (blob ? [] : f.urls || []).slice(0, 4)) {
      try { best = await usable(await grab(url, f.page)); if (!f.least || best.w >= f.least * 0.9) break; } catch { /* the next one */ }
    }
    blob = blob ? (await usable(blob)).blob : best?.blob;
    // Nothing could be fetched: what is on the screen is better than nothing.
    if (!blob && f.rect && frame === 0) return area(tab, f.rect, f.about);
    if (!blob) throw new Error('This picture could not be read');
    await store(tab, frame, blob, f.about);
  } catch (e) { fail(tab, frame, e); }
}
async function area(tab, r, about) {
  try {
    const shot = await (await fetch(await chrome.tabs.captureVisibleTab(tab.windowId, { format: 'png' }))).blob();
    const all = await createImageBitmap(shot);
    const k = all.width / r.view;
    const [x, y, w, h] = [r.x * k, r.y * k, r.w * k, r.h * k].map(Math.round);
    const c = new OffscreenCanvas(Math.max(1, w), Math.max(1, h));
    c.getContext('2d').drawImage(all, -x, -y);
    await store(tab, 0, await c.convertToBlob({ type: 'image/png' }), about);
  } catch (e) { fail(tab, 0, e); }
}
async function store(tab, frame, blob, about) {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let r;
  const parts = [];
  for (let i = 0; i < bytes.length; i += PART) parts.push({ op: 'save', data: base64(bytes.subarray(i, i + PART)), last: i + PART >= bytes.length, meta: about || {} });
  r = await talk(...parts);
  badge(r.twice ? '=' : '✓');
  await say(tab, frame, { state: r.twice ? 'twice' : 'saved', id: r.id, count: r.count, thumb: await small(blob) });
}
function fail(tab, frame, e) {
  const t = String(e?.message || e);
  badge('!');
  say(tab, frame, { state: 'bad', text: /host not found|forbidden|disconnected|exited/i.test(t) ? 'Tearsheet did not answer. Open the app, then Settings, Connect Chrome.' : t });
}

/// A picture as the page itself would load it.
async function grab(url, page) {
  let r = await fetch(url, { credentials: 'include' }).catch(() => null);
  if (!r?.ok && page?.startsWith('http') && url.startsWith('http')) {
    // Some sites answer only when they are told which page shows the picture, as Chrome does for the page itself.
    const id = 1 + Math.floor(Math.random() * 1e6);
    await chrome.declarativeNetRequest.updateSessionRules({ addRules: [{ id, action: { type: 'modifyHeaders', requestHeaders: [{ header: 'referer', operation: 'set', value: new URL(page).origin + '/' }] }, condition: { urlFilter: '|' + url.split('#')[0].slice(0, 1500), initiatorDomains: [chrome.runtime.id], resourceTypes: ['xmlhttprequest', 'other'] } }] });
    try { r = await fetch(url, { credentials: 'include', cache: 'reload' }); } finally { chrome.declarativeNetRequest.updateSessionRules({ removeRuleIds: [id] }); }
  }
  if (!r?.ok) throw new Error('The site did not give the picture');
  return r.blob();
}
/// Kept as it is when the app can read it; anything else (AVIF, for one) becomes a PNG.
async function usable(blob) {
  const b = new Uint8Array(await blob.slice(0, 12).arrayBuffer());
  const has = (at, s) => [...s].every((c, i) => b[at + i] === c.charCodeAt(0));
  const known = (b[0] === 0xff && b[1] === 0xd8) || has(1, 'PNG') || has(0, 'GIF8') || (has(0, 'RIFF') && has(8, 'WEBP'));
  const p = await createImageBitmap(blob);
  if (p.width < 8 || p.height < 8) throw new Error('This picture is too small');
  if (known) return { blob, w: p.width };
  const c = new OffscreenCanvas(p.width, p.height);
  c.getContext('2d').drawImage(p, 0, 0);
  return { blob: await c.convertToBlob({ type: 'image/png' }), w: p.width };
}
async function small(blob) {
  try {
    const p = await createImageBitmap(blob), k = Math.min(1, 160 / Math.max(p.width, p.height));
    const c = new OffscreenCanvas(Math.max(1, Math.round(p.width * k)), Math.max(1, Math.round(p.height * k)));
    c.getContext('2d').drawImage(p, 0, 0, c.width, c.height);
    return 'data:image/jpeg;base64,' + base64(new Uint8Array(await (await c.convertToBlob({ type: 'image/jpeg', quality: 0.8 })).arrayBuffer()));
  } catch { return ''; }
}
function base64(b) { let s = ''; for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000)); return btoa(s); }

/// Starts the app's little helper, says these messages one after the other, and answers with its last word.
function talk(...messages) {
  return new Promise((yes, no) => {
    const port = chrome.runtime.connectNative(HOST);
    let i = 0;
    port.onDisconnect.addListener(() => no(new Error(chrome.runtime.lastError?.message || 'disconnected')));
    port.onMessage.addListener(r => {
      speak(r.lang);
      if (!r.ok) { no(new Error(r.error || 'The app could not save it')); port.disconnect(); return; }
      if (++i < messages.length) port.postMessage(messages[i]); else { yes(r); port.disconnect(); }
    });
    port.postMessage(messages[0]);
  });
}
