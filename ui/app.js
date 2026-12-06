// viewfiles UI: plain JS, no bundler. Only the rows on screen are in the DOM (virtual list).
const { invoke, convertFileSrc } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const ROW = 26;
const SEP = navigator.userAgent.includes("Windows") ? "\\" : "/";

const st = { path: "", arch: null, items: [], shown: [], sel: 0, sort: "name", desc: false,
             req: 0, back: [], hidden: false, pinned: [], searching: false };

const join = (a, b) => (a.endsWith(SEP) ? a + b : a + SEP + b);
const parent = (p) => { const t = p.replace(/[\\/]+$/, ""); const i = t.lastIndexOf(SEP);
  if (i < 0) return p; const up = t.slice(0, i); return up === "" ? SEP : (/^[A-Za-z]:$/.test(up) ? up + SEP : up); };
const fmtSize = (n, dir) => dir ? "" : n < 1024 ? n + " B" : n < 1048576 ? (n / 1024).toFixed(1) + " KB"
  : n < 1073741824 ? (n / 1048576).toFixed(1) + " MB" : (n / 1073741824).toFixed(2) + " GB";
const fmtDate = (s) => s ? new Date(s * 1000).toLocaleString("vi-VN", { dateStyle: "short", timeStyle: "short" }) : "";
const isArchive = (n) => /\.(zip|7z)$/i.test(n);

function resort() {
  const k = st.sort, d = st.desc ? -1 : 1;
  st.shown = st.items.filter((e) => st.hidden || !e.hidden);
  if (!st.searching) st.shown.sort((a, b) => (b.is_dir - a.is_dir) ||
    d * (k === "name" ? a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" }) : (a[k] || 0) - (b[k] || 0)));
  $("spacer").style.height = st.shown.length * ROW + "px";
  st.sel = Math.min(st.sel, Math.max(0, st.shown.length - 1));
  draw();
}

function draw() {
  const list = $("list"), first = Math.floor(list.scrollTop / ROW);
  const n = Math.ceil(list.clientHeight / ROW) + 2, rows = $("rows");
  rows.style.transform = `translateY(${first * ROW}px)`;
  let html = "";
  for (let i = first; i < Math.min(first + n, st.shown.length); i++) {
    const e = st.shown[i];
    const ico = e.is_dir ? "📁" : isArchive(e.name) ? "🗜️" : "📄";
    const name = st.searching ? `${e.name} <span class="muted">${esc(parent(e.path))}</span>` : esc(e.name);
    html += `<div class="row${i === st.sel ? " sel" : ""}" data-i="${i}"><span><span class="ico">${ico}</span>${name}</span>` +
      `<span class="c-size">${fmtSize(e.size || 0, e.is_dir)}</span><span class="c-mod">${fmtDate(e.modified)}</span></div>`;
  }
  rows.innerHTML = html;
  const where = st.arch ? `${st.arch.file} › ${st.arch.dir || "/"}` : st.path;
  $("status").textContent = `${st.shown.length.toLocaleString("vi-VN")} mục · ${where}`;
}
const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

async function go(path, push = true) {
  if (push && (st.path || st.arch)) st.back.push(st.arch ? { arch: { ...st.arch } } : { path: st.path });
  st.arch = null; st.searching = false; $("q").value = "";
  st.path = path; $("addr").value = path; st.items = []; st.sel = 0; $("list").scrollTop = 0;
  resort();
  invoke("list_dir", { path, req: ++st.req });
}

let archCache = { file: "", all: [] };
async function goArchive(file, dir, push = true) {
  if (push) st.back.push(st.arch ? { arch: { ...st.arch } } : { path: st.path });
  if (archCache.file !== file) archCache = { file, all: await invoke("archive_list", { path: file }) };
  st.arch = { file, dir }; st.searching = false;
  $("addr").value = file + (dir ? SEP + dir.replaceAll("/", SEP) : "");
  st.items = archCache.all.filter((e) => (e.path.includes("/") ? e.path.slice(0, e.path.lastIndexOf("/")) : "") === dir)
    .map((e) => ({ name: e.path.split("/").pop(), path: e.path, is_dir: e.is_dir, size: e.size, modified: 0, hidden: false }));
  st.sel = 0; resort();
}

listen("listing", ({ payload: b }) => {
  if (b.req !== st.req) return;
  if (b.error) { $("status").textContent = "Lỗi: " + b.error; return; }
  st.items.push(...b.entries);
  resort();
});

function openItem(e) {
  if (!e) return;
  if (st.arch) {
    if (e.is_dir) return goArchive(st.arch.file, e.path);
    return invoke("archive_open", { path: st.arch.file, inner: e.path }).catch(alert);
  }
  if (e.is_dir) return go(e.path);
  if (isArchive(e.name)) return goArchive(e.path, "");
  invoke("open_path", { path: e.path }).catch(alert);
}

function goBack() {
  const h = st.back.pop(); if (!h) return;
  h.arch ? goArchive(h.arch.file, h.arch.dir, false) : go(h.path, false);
}
function goUp() {
  if (st.arch) return st.arch.dir ? goArchive(st.arch.file, st.arch.dir.includes("/") ? st.arch.dir.slice(0, st.arch.dir.lastIndexOf("/")) : "")
    : go(parent(st.arch.file));
  go(parent(st.path));
}

// Space preview
async function look() {
  const e = st.shown[st.sel]; if (!e || e.is_dir || st.arch) return;
  const box = $("lookbody"); $("looktitle").textContent = e.name; box.innerHTML = "…"; $("look").hidden = false;
  const p = await invoke("preview", { path: e.path }).catch((x) => ({ kind: "other", err: x }));
  const src = convertFileSrc(e.path);
  if (p.kind === "image") box.innerHTML = `<img src="${src}">`;
  else if (p.kind === "pdf") box.innerHTML = `<iframe src="${src}"></iframe>`;
  else if (p.kind === "video") box.innerHTML = `<video src="${src}" controls autoplay></video>`;
  else if (p.kind === "audio") box.innerHTML = `<audio src="${src}" controls autoplay></audio>`;
  else if (p.kind === "text") box.innerHTML = `<pre>${esc(p.text)}${p.truncated ? "\n\n… (cắt bớt)" : ""}</pre>`;
  else if (p.kind === "archive") {
    const all = await invoke("archive_list", { path: e.path }).catch(() => []);
    box.innerHTML = `<pre>${esc(all.slice(0, 2000).map((a) => (a.is_dir ? "📁 " : "   ") + a.path).join("\n"))}</pre>`;
  } else box.innerHTML = `<div class="muted">${esc(fmtSize(e.size, false))} · ${esc(fmtDate(e.modified))}<br>${esc(e.path)}</div>`;
}
const lookOpen = () => !$("look").hidden;
function closeLook() { $("look").hidden = true; $("lookbody").innerHTML = ""; }

// Search from the name index
let qTimer;
$("q").addEventListener("input", () => {
  clearTimeout(qTimer);
  qTimer = setTimeout(async () => {
    const q = $("q").value.trim();
    if (!q) return st.arch ? goArchive(st.arch.file, st.arch.dir, false) : go(st.path, false);
    const hits = await invoke("search", { query: q });
    st.searching = true; st.items = hits.map((h) => ({ ...h, size: 0, modified: 0, hidden: false })); st.sel = 0; resort();
    $("status").textContent = `${hits.length} kết quả cho "${q}" (chỉ mục tên)`;
  }, 120);
});

function move(d) {
  st.sel = Math.max(0, Math.min(st.shown.length - 1, st.sel + d));
  const list = $("list"), y = st.sel * ROW;
  if (y < list.scrollTop) list.scrollTop = y;
  else if (y + ROW > list.scrollTop + list.clientHeight) list.scrollTop = y + ROW - list.clientHeight;
  draw();
  if (lookOpen()) look();
}

document.addEventListener("keydown", (ev) => {
  const typing = ev.target.tagName === "INPUT";
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "l") { ev.preventDefault(); $("addr").select(); return; }
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "f") { ev.preventDefault(); $("q").select(); return; }
  if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "h") { ev.preventDefault(); st.hidden = !st.hidden;
    invoke("set_show_hidden", { on: st.hidden }); resort(); return; }
  if (ev.altKey && ev.key === "ArrowLeft") return goBack();
  if (ev.altKey && ev.key === "ArrowUp") return goUp();
  if (typing) {
    if (ev.target.id === "addr" && ev.key === "Enter") { const v = $("addr").value.trim(); isArchive(v) ? goArchive(v, "") : go(v); $("list").focus(); }
    if (ev.target.id === "q" && (ev.key === "ArrowDown" || ev.key === "Enter")) { $("list").focus(); if (ev.key === "Enter") openItem(st.shown[st.sel]); }
    if (ev.key === "Escape") $("list").focus();
    return;
  }
  if (ev.key === " ") { ev.preventDefault(); lookOpen() ? closeLook() : look(); }
  else if (ev.key === "Escape" && lookOpen()) closeLook();
  else if (ev.key === "ArrowDown") { ev.preventDefault(); move(1); }
  else if (ev.key === "ArrowUp") { ev.preventDefault(); move(-1); }
  else if (ev.key === "PageDown") move(Math.floor($("list").clientHeight / ROW));
  else if (ev.key === "PageUp") move(-Math.floor($("list").clientHeight / ROW));
  else if (ev.key === "Home") move(-1e9);
  else if (ev.key === "End") move(1e9);
  else if (ev.key === "Enter") { closeLook(); openItem(st.shown[st.sel]); }
  else if (ev.key === "Backspace") goUp();
});

$("list").addEventListener("scroll", draw);
window.addEventListener("resize", draw);
$("rows").addEventListener("click", (ev) => { const r = ev.target.closest(".row"); if (r) { st.sel = +r.dataset.i; draw(); } });
$("rows").addEventListener("dblclick", (ev) => { const r = ev.target.closest(".row"); if (r) openItem(st.shown[+r.dataset.i]); });
$("look").addEventListener("click", (ev) => { if (ev.target.id === "look") closeLook(); });
$("back").onclick = goBack; $("up").onclick = goUp;
$("cols").addEventListener("click", (ev) => { const k = ev.target.dataset.k; if (!k) return;
  st.desc = st.sort === k ? !st.desc : false; st.sort = k; resort(); });
$("pin").onclick = () => { if (!st.path || st.pinned.includes(st.path)) return;
  st.pinned.push(st.path); invoke("set_pinned", { pinned: st.pinned }); drawPlaces(); };

let places = { roots: [], home: null };
function drawPlaces() {
  const item = (p, label) => `<div class="place" data-p="${esc(p)}" title="${esc(p)}">${esc(label || p)}</div>`;
  $("places").innerHTML = (places.home ? item(places.home, "🏠 Thư mục nhà") : "") + places.roots.map((r) => item(r, "💽 " + r)).join("");
  $("pins").innerHTML = st.pinned.map((p) => item(p, "📌 " + (p.split(/[\\/]/).filter(Boolean).pop() || p))).join("") ||
    `<div class="muted">Bấm ☆ để ghim thư mục, ví dụ ổ NAS</div>`;
}
document.getElementById("side").addEventListener("click", (ev) => { const p = ev.target.closest(".place"); if (p) go(p.dataset.p); });
document.getElementById("side").addEventListener("contextmenu", (ev) => { const p = ev.target.closest("#pins .place"); if (!p) return;
  ev.preventDefault(); st.pinned = st.pinned.filter((x) => x !== p.dataset.p); invoke("set_pinned", { pinned: st.pinned }); drawPlaces(); });

async function pollIndex() {
  const s = await invoke("index_status");
  $("ixstat").textContent = s.ready ? `Chỉ mục tên: ${s.entries.toLocaleString("vi-VN")} mục` : "Đang dựng chỉ mục tên…";
  setTimeout(pollIndex, s.ready ? 15000 : 1500);
}

(async () => {
  places = await invoke("places");
  st.pinned = places.pinned; st.hidden = places.show_hidden;
  drawPlaces();
  go(places.home || places.roots[0] || SEP, false);
  $("list").focus();
  pollIndex();
})();

// Click outside the preview box closes it
$("look").addEventListener("click", (ev) => { if (ev.target.id === "look") closeLook(); });
