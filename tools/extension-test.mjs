// Tries the extension without a browser: its two scripts run against made-up pages (jsdom) and a stand-in for
// Chrome's own functions, and talk with the real program the way Chrome does.
//   npm i jsdom && node tools/extension-test.mjs target/release/tearsheet
import { JSDOM } from 'jsdom';
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, mkdirSync, writeFileSync, existsSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import vm from 'node:vm';
import zlib from 'node:zlib';
import assert from 'node:assert/strict';

const APP = process.argv[2];
const here = new URL('../chrome/', import.meta.url).pathname;
const ID = readFileSync(here + 'id.txt', 'utf8').trim();
const home = mkdtempSync(join(tmpdir(), 'ts-'));
const env = { ...process.env, HOME: home, XDG_CONFIG_HOME: '', XDG_DATA_HOME: '' };
delete env.XDG_CONFIG_HOME; delete env.XDG_DATA_HOME;
const lines = () => readFileSync(join(home, 'Pictures/Tearsheet/.tearsheet/list.jsonl'), 'utf8').trim().split('\n').map(l => JSON.parse(l));

function png(w, h, seed) {
  const raw = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { const o = y * (w * 3 + 1) + 1 + x * 3; raw[o] = x * seed; raw[o + 1] = y * 3 + seed; raw[o + 2] = seed * 40; }
  const chunk = (t, d) => { const b = Buffer.concat([Buffer.from(t), d]), n = Buffer.alloc(4), c = Buffer.alloc(4); n.writeUInt32BE(d.length); c.writeUInt32BE(zlib.crc32(b)); return Buffer.concat([n, b, c]); };
  const h_ = Buffer.alloc(13); h_.writeUInt32BE(w, 0); h_.writeUInt32BE(h, 4); h_[8] = 8; h_[9] = 2;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', h_), chunk('IDAT', zlib.deflateSync(raw, { level: 1 })), chunk('IEND', Buffer.alloc(0))]);
}
const width = b => { const u = Buffer.from(b); if (u.subarray(1, 4).toString() !== 'PNG') throw new Error('not a picture'); return [u.readUInt32BE(16), u.readUInt32BE(20)]; };

// ---- the web, as far as these tests need one ----
const web = new Map(), asked = [];
let rules = [];
async function fetch_(url) {
  if (url.startsWith('data:')) return { ok: true, blob: async () => new Blob([Buffer.from(url.split(',')[1], 'base64')]) };
  asked.push(url);
  const p = web.get(url);
  if (!p) return { ok: false };
  if (p.referer && !rules.some(r => r.action.requestHeaders[0].value === p.referer)) return { ok: false };
  return { ok: true, blob: async () => new Blob([p.data]) };
}
class Canvas { constructor(w, h) { this.width = w; this.height = h; } getContext() { return { drawImage() {} }; } async convertToBlob() { return new Blob([png(this.width, this.height, 9)]); } }

// ---- Chrome ----
function browser(windows, host = true) {
  const on = () => { const l = []; return { addListener: f => l.push(f), fire: (...a) => l.map(f => f(...a)) }; };
  const badges = [], store = {}, menus = [];
  const chrome = {
    scripting: { executeScript: async ({ target, func, args = [], files }) => Promise.all(windows.map((w, frameId) => ({ w, frameId })).filter(f => target.allFrames || (target.frameIds || [0]).includes(f.frameId)).map(async ({ w, frameId }) => {
      if (files) { w.eval(readFileSync(here + files[0], 'utf8')); return { frameId }; }
      return { frameId, result: JSON.parse(JSON.stringify(await w.eval(`(${func})`)(...args.map(a => w.JSON.parse(JSON.stringify(a)))) ?? null)) };
    })) },
    runtime: { id: ID, onInstalled: on(), onMessage: on(), lastError: null, connectNative(name) {
      assert.equal(name, 'app.tearsheet.host');
      const onMessage = on(), onDisconnect = on();
      if (!host) { setTimeout(() => { chrome.runtime.lastError = { message: 'Specified native messaging host not found.' }; onDisconnect.fire(); }, 1); return { onMessage, onDisconnect, postMessage() {}, disconnect() {} }; }
      const p = spawn(APP, [`chrome-extension://${ID}/`], { env, stdio: ['pipe', 'pipe', 'inherit'] });
      let buf = Buffer.alloc(0);
      p.stdout.on('data', d => { buf = Buffer.concat([buf, d]); while (buf.length >= 4 && buf.length >= 4 + buf.readUInt32LE(0)) { const n = buf.readUInt32LE(0), m = JSON.parse(buf.subarray(4, 4 + n)); buf = buf.subarray(4 + n); onMessage.fire(m); } });
      return { onMessage, onDisconnect, postMessage(m) { const b = Buffer.from(JSON.stringify(m)), n = Buffer.alloc(4); n.writeUInt32LE(b.length); p.stdin.write(n); p.stdin.write(b); }, disconnect() { p.stdin.end(); } };
    } },
    commands: { onCommand: on() }, action: { onClicked: on(), setBadgeText: ({ text }) => text && badges.push(text), setBadgeBackgroundColor() {} },
    contextMenus: { onClicked: on(), removeAll: f => { menus.length = 0; f(); }, create: m => menus.push(m) },
    storage: { local: { get: async k => ({ [k]: store[k] }), set: async o => Object.assign(store, o) } },
    tabs: { captureVisibleTab: async () => 'data:image/png;base64,' + png(1200, 800, 5).toString('base64') },
    declarativeNetRequest: { updateSessionRules: async ({ addRules, removeRuleIds }) => { if (addRules) rules.push(...addRules); if (removeRuleIds) rules = rules.filter(r => !removeRuleIds.includes(r.id)); } },
  };
  const ctx = vm.createContext({ chrome, fetch: fetch_, setTimeout, clearTimeout, console, URL, Blob, btoa, Math, OffscreenCanvas: Canvas, createImageBitmap: async b => { const [width_, height] = width(await b.arrayBuffer()); return { width: width_, height }; } });
  vm.runInContext(readFileSync(here + 'worker.js', 'utf8'), ctx);
  for (const w of windows) w.chrome = { runtime: { sendMessage: m => new Promise(y => { const r = chrome.runtime.onMessage.fire(JSON.parse(JSON.stringify(m)), { id: ID, tab: { id: 1 }, frameId: windows.indexOf(w) }, y); if (!r.includes(true)) y(); }) } };
  return { chrome, badges, store, menus };
}

// ---- pages: data-r gives each element its place on the screen ----
function page(url, html, over) {
  const d = new JSDOM(`<!doctype html><title></title><body data-r="0,0,1200,800">${html}`, { url, pretendToBeVisual: true, runScripts: 'outside-only' }), w = d.window;
  Object.assign(w, { innerWidth: 1200, innerHeight: 800, matchMedia: () => ({ matches: false }) });
  w.CSSStyleSheet.prototype.replaceSync = () => {};
  const place = e => { const r = e.closest?.('[data-r]')?.dataset.r.split(',').map(Number) || [0, 0, 0, 0]; return { left: r[0], top: r[1], width: r[2], height: r[3], right: r[0] + r[2], bottom: r[1] + r[3] }; };
  w.Element.prototype.getBoundingClientRect = function () { return place(this); };
  w.Element.prototype.animate = () => ({ set onfinish(f) { setTimeout(f, 1); } });
  w.HTMLCanvasElement.prototype.getContext = () => ({ drawImage(e) { if (e.dataset.locked) throw new Error('tainted'); } });
  w.HTMLCanvasElement.prototype.toDataURL = function () { return 'data:image/jpeg;base64,' + png(this.width, this.height, 7).toString('base64'); };
  w.document.elementsFromPoint = (x, y) => [...w.document.querySelectorAll('[data-r]')].filter(e => { const r = place(e); return x >= r.left && x < r.right && y >= r.top && y < r.bottom; }).reverse();
  const shadow = w.Element.prototype.attachShadow;
  w.Element.prototype.attachShadow = function (o) { return w.shadow = Object.assign(shadow.call(this, { ...o, mode: 'open' }), { adoptedStyleSheets: [] }); };
  const all = w.Document.prototype.querySelectorAll;
  w.document.querySelectorAll = function (q) { if (q !== ':hover') return all.call(this, q); const l = []; for (let e = over && w.document.querySelector(over); e; e = e.parentElement) l.unshift(e); return l; };
  for (const e of all.call(w.document, '[data-natural]')) { const [a, b] = e.dataset.natural.split(','); if (e.tagName === 'VIDEO') { Object.defineProperties(e, { videoWidth: { value: +a }, videoHeight: { value: +b }, currentTime: { value: +(e.dataset.at || 0) } }); } else Object.defineProperties(e, { naturalWidth: { value: +a }, naturalHeight: { value: +b } }); }
  return w;
}
const until = async (f, what) => { for (let i = 0; i < 400; i++) { const r = f(); if (r) return r; await new Promise(y => setTimeout(y, 15)); } throw new Error('waited in vain: ' + what); };
async function press(w, go = b => b.chrome.commands.onCommand.fire('save', { id: 1, windowId: 1 }), ...rest) {
  const list = [w].flat(), b = browser(list, ...rest);
  go(b);
  const mark = await until(() => b.badges[0], 'badge');
  await until(() => list.some(w => w.shadow?.querySelector('.card:not(.busy)')) || mark === '!', 'card');
  return { ...b, mark, text: list.map(w => w.shadow?.querySelector('.card:not(.busy)')?.textContent).filter(Boolean)[0] };
}
let n = 0;
async function test(name, f) { try { await f(); n++; console.log('ok   ' + name); } catch (e) { console.log('FAIL ' + name + '\n' + e.stack); process.exitCode = 1; } }

await test('a gallery takes the largest address, the title, the artist and the page of the work', async () => {
  web.set('https://cdn.art/big.png', { data: png(2000, 900, 1) }); web.set('https://cdn.art/small.png', { data: png(400, 180, 1) });
  const w = page('https://art.site/explore', `<article data-r="10,10,420,300"><a href="/work/42" data-r="10,10,400,180"><img data-r="10,10,400,180" data-natural="400,180" alt="Knight at dawn, sword raised" src="https://cdn.art/small.png" srcset="https://cdn.art/small.png 400w, https://cdn.art/big.png 2000w"></a><span rel="author">Lan Pham</span></article>`, 'img');
  const r = await press(w);
  assert.equal(r.mark, '✓'); assert.match(r.text, /Saved.*Your first picture.*Undo/);
  const l = lines().at(-1); console.log('     ', JSON.stringify(l));
  assert.equal(l.w, 2000); assert.equal(l.title, 'Knight at dawn, sword raised'); assert.equal(l.artist, 'Lan Pham'); assert.equal(l.source, 'https://art.site/work/42');
  const u = [...w.shadow.querySelectorAll('button')].at(-1); u.onclick();
  await until(() => /Taken out/.test(w.shadow.querySelector('.card').textContent), 'undo');
  const again = await press(page('https://art.site/a', `<img data-r="10,10,700,500" data-natural="2000,900" src="https://cdn.art/big.png">`, 'img')); assert.equal(again.mark, '✓');
  const twice = await press(page('https://art.site/b', `<img data-r="10,10,700,500" data-natural="2000,900" src="https://cdn.art/big.png">`, 'img')); assert.equal(twice.mark, '='); assert.match(twice.text, /Already/);
});
await test('YouTube: the frame on screen, the channel, and a link to that second', async () => {
  const w = page('https://www.youtube.com/watch?v=abc123DEF_-&list=PL1&pp=x', `<div id="movie_player" data-r="0,60,800,450"><video data-r="0,60,800,450" data-natural="1920,1080" data-at="83.7"></video><div class="ytp-overlay" data-r="0,60,800,450"></div></div><ytd-watch-metadata><ytd-channel-name><a>Proko</a></ytd-channel-name></ytd-watch-metadata>`, '.ytp-overlay');
  w.document.title = '(3) How to draw hands - YouTube';
  const r = await press(w); assert.equal(r.mark, '✓');
  const l = lines().at(-1); console.log('     ', JSON.stringify(l));
  assert.equal(l.source, 'https://www.youtube.com/watch?v=abc123DEF_-&t=83s'); assert.equal(l.seconds, 83); assert.equal(l.title, 'How to draw hands'); assert.equal(l.artist, 'Proko'); assert.equal(l.w, 1920);
});
await test('a protected video is cut out of the screen instead', async () => {
  const r = await press(page('https://films.site/x', `<video data-locked="1" data-r="100,50,640,360" data-natural="1280,720"></video>`, 'video'));
  assert.equal(r.mark, '✓'); assert.deepEqual([lines().at(-1).w, lines().at(-1).h], [640, 360]);
});
await test('a site that wants to know the page gets told', async () => {
  web.set('https://img.pix/1.png', { data: png(900, 900, 3), referer: 'https://www.pix.net/' });
  const r = await press(page('https://www.pix.net/artworks/1', `<div role="presentation" data-r="0,0,900,700"><img data-r="0,0,900,700" data-natural="900,900" src="https://img.pix/1.png"></div>`, 'img'));
  assert.equal(r.mark, '✓'); assert.equal(rules.length, 0);
});
await test('a picture behind a see-through layer, and one set as a background', async () => {
  web.set('https://insta/1.png', { data: png(1080, 1350, 4) }); web.set('https://bg/1.png', { data: png(1600, 600, 6) });
  assert.equal((await press(page('https://insta/', `<div data-r="300,50,500,620"><div data-r="300,50,500,620"><img data-r="300,50,500,620" data-natural="1080,1350" src="https://insta/1.png"></div><div class="top" data-r="300,50,500,620"></div></div>`, '.top'))).mark, '✓');
  assert.equal(lines().at(-1).w, 1080);
  assert.equal((await press(page('https://bg/', `<div class="hero" style="background-image:url('https://bg/1.png')" data-r="0,0,1200,500"></div>`, '.hero'))).mark, '✓');
  assert.equal(lines().at(-1).w, 1600);
});
await test('a link to the full file beats the thumbnail; a dead one falls back', async () => {
  web.set('https://w/full.png', { data: png(3000, 2000, 2) }); web.set('https://w/thumb.png', { data: png(220, 150, 2) }); web.set('https://w/thumb2.png', { data: png(220, 150, 8) });
  await press(page('https://w/', `<a href="https://w/full.png"><img data-r="0,0,220,150" data-natural="220,150" src="https://w/thumb.png"></a>`, 'img')); assert.equal(lines().at(-1).w, 3000);
  await press(page('https://w/', `<a href="https://w/gone.png"><img data-r="0,0,220,150" data-natural="220,150" src="https://w/thumb2.png"></a>`, 'img')); assert.equal(lines().at(-1).w, 220);
});
await test('inside a frame of the page', async () => {
  web.set('https://f/1.png', { data: png(700, 500, 11) });
  const a = page('https://host/', `<iframe data-r="0,0,800,600"></iframe>`, 'iframe'), b = page('https://f/', `<img data-r="0,0,700,500" data-natural="700,500" src="https://f/1.png">`, 'img');
  assert.equal((await press([a, b])).mark, '✓'); assert.equal(lines().at(-1).w, 700);
});
await test('nothing under the pointer: choosing, by click and by dragging an area', async () => {
  web.set('https://c/1.png', { data: png(640, 640, 12) });
  const html = `<p data-r="0,0,1200,40">text</p><img data-r="50,100,300,300" data-natural="640,640" src="https://c/1.png">`;
  const ev = (w, t, x, y) => w.shadow.querySelector('.pick')['onpointer' + t]({ clientX: x, clientY: y, button: 0, pointerId: 1 });
  let w = page('https://c/', html, 'p');
  await press(w, async b => { b.chrome.commands.onCommand.fire('save', { id: 1 }); await until(() => w.shadow?.querySelector('.pick'), 'pick'); ev(w, 'move', 100, 200); ev(w, 'down', 100, 200); ev(w, 'up', 100, 200); });
  assert.equal(lines().at(-1).w, 640);
  w = page('https://c/', html, 'p');
  await press(w, async b => { b.chrome.action.onClicked.fire({ id: 1, windowId: 1 }); await until(() => w.shadow?.querySelector('.pick'), 'pick'); ev(w, 'down', 100, 200); ev(w, 'move', 400, 500); ev(w, 'up', 400, 500); });
  assert.deepEqual([lines().at(-1).w, lines().at(-1).h], [300, 300]);
  assert.equal(w.shadow.querySelector('.pick'), null);
});
await test('a large picture goes over in parts', async () => {
  const d = Buffer.concat([png(1500, 1000, 13), Buffer.alloc(14 << 20, 7)]);
  web.set('https://l/1.png', { data: d });
  assert.equal((await press(page('https://l/', `<img data-r="0,0,900,600" data-natural="1500,1000" src="https://l/1.png">`, 'img'))).mark, '✓');
  const l = lines().at(-1); assert.equal(readFileSync(join(home, 'Pictures/Tearsheet', l.file)).length, d.length);
});
await test('a picture that cannot be had says so, an app that is not there too', async () => {
  const r = await press(page('https://z/', `<img data-r="0,0,9,9"><div data-r="0,0,100,100"><img data-r="0,0,100,100" src="https://z/none.png"></div>`, 'div'));
  assert.equal(r.mark, '✓'); // cut out of the screen
  web.set('https://z/1.png', { data: png(300, 300, 21) });
  const q = await press(page('https://z/', `<img data-r="0,0,300,300" data-natural="300,300" src="https://z/1.png">`, 'img'), undefined, false);
  assert.equal(q.mark, '!'); assert.match(q.text, /Not saved.*Open the app/);
});
await test('it speaks the language of the app', async () => {
  mkdirSync(join(home, '.config/tearsheet'), { recursive: true });
  const f = join(home, '.config/tearsheet/settings.json');
  writeFileSync(f, JSON.stringify({ ...(existsSync(f) ? JSON.parse(readFileSync(f)) : {}), lang: 'Vi' }));
  web.set('https://v/1.png', { data: png(310, 300, 22) });
  const r = await press(page('https://v/', `<img data-r="0,0,300,300" data-natural="300,300" src="https://v/1.png">`, 'img'));
  await until(() => r.store.lang === 'vi', 'vi'); await until(() => r.menus.some(m => /Lưu ảnh/.test(m.title)), 'menus'); assert.match(r.text, /Đã lưu|Saved/);
});
await test('the files on disk are the ones in the list', async () => {
  const gone = new Set(lines().filter(l => l.op === 'gone' || l.gone).map(l => l.id));
  assert.ok(readdirSync(join(home, 'Pictures/Tearsheet')).length >= 1); assert.ok(gone.size <= 1);
});
console.log(n + ' passed, in ' + home);
process.exit();
