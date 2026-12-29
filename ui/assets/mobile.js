/* Relay 浏览器端 */

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => Array.from(r.querySelectorAll(s));

const M = {
  shares: [],
  cwd: { sid: '', rel: '', name: '文件' },
  picked: new Set(),
  entries: [],
  texts: [],
  tasks: [],
  pvIndex: -1,
  pvRows: [],
};

const IMG = /\.(jpe?g|png|gif|webp|avif|bmp|svg)$/i;
const TEXT = /\.(txt|md|json|log|csv|js|ts|css|html|xml|yml|yaml|toml|ini|rs|py|sh)$/i;
const PDF = /\.pdf$/i;
const VIDEO = /\.(mp4|mov|m4v|webm)$/i;

/* ---------------- 基础 ---------------- */

async function api(path, opt = {}) {
  const res = await fetch(path, {
    headers: opt.body ? { 'content-type': 'application/json' } : undefined,
    ...opt,
  });
  const text = await res.text();
  let data = null;
  try { data = text ? JSON.parse(text) : null; } catch (e) { data = { error: text }; }
  if (!res.ok) {
    const err = new Error((data && data.error) || '请求失败');
    err.status = res.status;
    throw err;
  }
  return data;
}

function toast(msg) {
  const el = $('#toast');
  if (!el) return;
  el.textContent = msg;
  el.classList.add('on');
  clearTimeout(toastTimers[0]);
  toastTimers[0] = setTimeout(() => el.classList.remove('on'), 2000);
}
const toastTimers = [0];

/// 局域网页面通过 HTTP 访问时不是安全上下文，navigator.clipboard 不可用，
/// 此时退回临时 textarea + execCommand('copy')。
async function copyText(text) {
  if (window.isSecureContext && navigator.clipboard && navigator.clipboard.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return;
    } catch (e) {}
  }
  const ta = document.createElement('textarea');
  ta.value = text;
  ta.setAttribute('readonly', '');
  ta.style.cssText = 'position:fixed;left:-9999px;opacity:0;';
  document.body.appendChild(ta);
  ta.focus({ preventScroll: true });
  ta.select();
  ta.setSelectionRange(0, ta.value.length);
  let ok = false;
  try { ok = document.execCommand('copy'); } catch (e) {}
  ta.remove();
  if (!ok) throw new Error('copy failed');
}

function fmtBytes(n) {
  if (!n) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0, v = n;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return (i === 0 ? v : v.toFixed(v >= 100 ? 0 : 1)) + ' ' + u[i];
}

function ago(ts) {
  const s = Math.max(0, Math.floor(Date.now() / 1000) - ts);
  if (s < 60) return '刚刚';
  if (s < 3600) return Math.floor(s / 60) + ' 分钟前';
  if (s < 86400) return Math.floor(s / 3600) + ' 小时前';
  return Math.floor(s / 86400) + ' 天前';
}

function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

function icon(id, cls = '') {
  return `<svg class="i ${cls}"><use href="#i-${id}"/></svg>`;
}

function setFileCount(v) {
  const el = $('#p-files .count');
  if (el) el.textContent = v;
}

function fileIcon(name, dir) {
  if (dir) return 'folder';
  if (IMG.test(name)) return 'image';
  if (VIDEO.test(name)) return 'film';
  if (/\.(zip|rar|7z|tar|gz)$/i.test(name)) return 'archive';
  if (TEXT.test(name)) return 'text';
  return 'file';
}

/* ---------------- 主题 ---------------- */

const TK = 'relay.theme';
function applyTheme(mode) {
  const dark = mode === 'dark' || (mode === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  $$('.themeIco').forEach(i => i.innerHTML = `<use href="#i-${dark ? 'sun' : 'moon'}"/>`);
}
function toggleTheme() {
  const cur = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
  localStorage.setItem(TK, cur);
  applyTheme(cur);
}

/* ---------------- 认证 ---------------- */

function keyFromHash() {
  const h = location.hash.replace(/^#/, '');
  if (/^[0-9a-f]{32,}$/i.test(h)) return h;
  return null;
}

async function authenticate() {
  const key = keyFromHash();
  if (key) {
    try {
      await api('/api/auth', { method: 'POST', body: JSON.stringify({ key }) });
      history.replaceState(null, '', location.pathname + location.search);
      return true;
    } catch (e) {
      // 网络瞬断时保留密钥，刷新页面即可重试；密钥确实无效或已刷新时才清除。
      if (e.status) history.replaceState(null, '', location.pathname + location.search);
      showLogin('密钥无效或已被刷新，请在电脑上重新扫码');
      return false;
    }
  }
  try {
    const s = await api('/api/session');
    if (s.role === 'guest' || s.role === 'admin') return true;
  } catch (e) { /* 未登录 */ }
  showLogin('');
  return false;
}

function showLogin(msg) {
  $('#login').hidden = false;
  $('#loginErr').textContent = msg || '';
  setTimeout(() => $('#loginCode')?.focus(), 120);
}

/* ---------------- 文件 ---------------- */

function renderFiles() {
  const box = $('#fileGroups');
  const groups = [];

  // 刚共享
  if (!M.cwd.sid) {
    groups.push(`<div class="grp"><span>刚共享</span><span>${M.outboxCount ? M.outboxCount + ' 项 · ' + M.keepDays + ' 天后清理' : ''}</span></div>
      <ul class="list" id="outboxList"></ul>`);
    groups.push(`<div class="grp">目录</div><ul class="list" id="dirList"></ul>`);
  }

  const files = M.entries.filter(e => !e.dir);
  const dirs = M.entries.filter(e => e.dir);

  if (M.cwd.sid) {
    if (dirs.length) groups.push(`<div class="grp">目录</div><ul class="list" id="dirList"></ul>`);
    if (files.length) groups.push(`<div class="grp">文件</div><ul class="list" id="fileList"></ul>`);
    if (!M.entries.length) groups.push(`<div class="empty-state">这个目录是空的</div>`);
  } else {
    if (files.length) groups.push(`<div class="grp">文件</div><ul class="list" id="fileList"></ul>`);
  }

  box.innerHTML = groups.join('');

  const outbox = $('#outboxList');
  if (outbox) {
    outbox.innerHTML = (M.outbox || []).length
      ? M.outbox.map(e => row(e, 'outbox')).join('')
      : `<li class="row empty-row">还没有刚共享的文件</li>`;
  }

  const dl = $('#dirList');
  if (dl) {
    dl.innerHTML = M.cwd.sid
      ? dirs.map(e => row(e)).join('')
      : (M.shares.length
        ? M.shares.map(s => `<li class="row" data-item data-kind="dir" data-sid="${s.id}" data-rel="" data-name="${esc(s.name)}">
            <span class="cbx">${icon('check', 12)}</span>
            <span class="fic">${icon('folder')}</span>
            <div class="meta"><div class="nm">${esc(s.name)}</div><div class="sub">${s.writable ? '可写' : '只读'}</div></div>
            <span class="sz mono">${s.writable ? '可写' : '只读'}</span>
            ${icon('chev-r', 'chev')}
          </li>`).join('')
        : `<li class="row empty-row">电脑上还没有添加共享目录</li>`);
  }

  const fl = $('#fileList');
  if (fl) fl.innerHTML = files.map(e => row(e)).join('');

  setFileCount(M.cwd.sid
    ? `${M.entries.length} 项`
    : `共享 · ${M.shares.length} 个目录`);
  const crumb = $('#p-files .crumb');
  if (crumb) {
    const root = !M.cwd.sid;
    const label = root ? '文件' : (M.cwd.rel ? M.cwd.name : (M.cwd.name || '文件'));
    crumb.textContent = (root ? '' : '‹ ') + label;
    crumb.dataset.back = root ? '' : '1';
    crumb.title = root ? '' : '返回上一级';
  }

  bindRows();
}

function row(e, kind) {
  const dir = e.dir;
  const size = dir ? (e.count != null ? e.count + ' 项' : '目录') : fmtBytes(e.size);
  return `<li class="row" data-item data-kind="${dir ? 'dir' : 'file'}" data-name="${esc(e.name)}" data-rel="${esc(e.rel || e.name)}" data-size="${e.size}">
    <span class="cbx">${icon('check', 12)}</span>
    <span class="fic">${icon(fileIcon(e.name, dir))}</span>
    <div class="meta"><div class="nm">${esc(e.name)}</div><div class="sub">${size}${dir ? '' : ' · ' + ago(e.mtime)}</div></div>
    <span class="sz mono">${size}</span>
    ${dir ? icon('chev-r', 'chev') : ''}
  </li>`;
}

function bindRows() {
  $$('.row[data-item]').forEach(r => {
    r.addEventListener('click', () => {
      if (document.body.classList.contains('sel')) {
        const k = r.dataset.rel + '|' + r.dataset.sid;
        if (M.picked.has(k)) M.picked.delete(k); else M.picked.add(k);
        r.classList.toggle('picked', M.picked.has(k));
        updateSel();
        return;
      }
      if (r.dataset.kind === 'dir') {
        if (r.dataset.sid !== undefined) {
          enter(r.dataset.sid, '', r.dataset.name);
        } else {
          enter(M.cwd.sid, r.dataset.rel, r.dataset.name);
        }
      } else {
        openPreview(r);
      }
    });
  });
}

async function enter(sid, rel, name) {
  try {
    const d = await api(`/api/files?sid=${encodeURIComponent(sid)}&rel=${encodeURIComponent(rel)}`);
    M.cwd = { sid, rel, name: rel ? name : (M.shares.find(s => s.id === sid)?.name || name) };
    M.entries = (d.entries || []).map(e => ({ ...e, rel: rel ? rel + '/' + e.name : e.name }));
    renderFiles();
  } catch (e) { toast(e.message); }
}

function goRoot() {
  M.cwd = { sid: '', rel: '', name: '文件' };
  M.entries = [];
  renderFiles();
  loadRoot();
}

/// 返回上一级：共享目录根回到目录总览，子目录回到父目录。
function back() {
  if (!M.cwd.sid) return;
  const rel = M.cwd.rel;
  if (!rel) { goRoot(); return; }
  const parts = rel.split('/').filter(Boolean);
  parts.pop();
  const parent = parts.join('/');
  const name = parts.length
    ? parts[parts.length - 1]
    : (M.shares.find(s => s.id === M.cwd.sid)?.name || '文件');
  M.picked.clear();
  document.body.classList.remove('sel');
  updateSel();
  enter(M.cwd.sid, parent, name);
}

function updateSel() {
  const bar = $('#selBar');
  const n = M.picked.size;
  bar.classList.toggle('on', n > 0);
  const size = Array.from(M.picked).reduce((a, k) => {
    const rel = k.split('|')[0];
    const e = M.entries.find(x => x.rel === rel) || (M.outbox || []).find(x => x.name === rel);
    return a + (e ? e.size : 0);
  }, 0);
  $('#selCount').textContent = n;
  $('#selSize').textContent = fmtBytes(size);
}

function toggleSelect() {
  const on = document.body.classList.toggle('sel');
  $('#selBtn').textContent = on ? '完成' : '选择';
  if (!on) {
    M.picked.clear();
    $$('.row.picked').forEach(r => r.classList.remove('picked'));
    updateSel();
  }
}

/* ---------------- 预览 ---------------- */

function openPreview(r) {
  const name = r.dataset.name;
  const rel = r.dataset.rel;
  const sid = M.cwd.sid || '__outbox';
  const url = `/api/preview?sid=${encodeURIComponent(sid)}&rel=${encodeURIComponent(rel)}`;
  const dl = `/api/download?sid=${encodeURIComponent(sid)}&rel=${encodeURIComponent(rel)}`;
  const pv = $('#pv');
  $('#pvName').textContent = name;
  $('#pvMeta').textContent = '';
  $('#pvInfo').textContent = '';
  const fr = $('#pvFootRight');
  if (fr) {
    const e = M.entries.find(x => x.rel === rel) || (M.outbox || []).find(x => x.name === rel);
    fr.textContent = e ? fmtBytes(e.size) + ' · ' + ago(e.mtime) : '';
  }
  $('#pvDl').onclick = () => { location.href = dl; };

  const stage = $('#pvStage');
  if (IMG.test(name)) {
    stage.innerHTML = `<img class="pv-img" src="${url}" alt="${esc(name)}">`;
  } else if (TEXT.test(name)) {
    stage.innerHTML = `<div class="pv-text" id="pvText">加载中…</div>`;
    fetch(url).then(r => r.text()).then(t => {
      const box = $('#pvText');
      if (box) box.textContent = t.slice(0, 200000);
    }).catch(() => { $('#pvText').textContent = '无法预览，请下载后查看'; });
  } else if (PDF.test(name)) {
    stage.innerHTML = `<iframe class="pv-frame" src="${url}" title="${esc(name)}"></iframe>`;
  } else {
    stage.innerHTML = `<div class="pv-none">
      <div class="pv-none-ic">${icon(fileIcon(name, false), 'lg')}</div>
      <div class="pv-none-nm">${esc(name)}</div>
      <div class="pv-none-tip">此格式无法在浏览器内预览，下载后可查看</div>
      <a class="btn primary" href="${dl}">下载</a>
    </div>`;
  }

  pv.classList.add('on');
  pv.setAttribute('aria-hidden', 'false');
  document.body.style.overflow = 'hidden';
  $('.app')?.setAttribute('inert', '');
  pv.focus();
}

function closePreview() {
  const pv = $('#pv');
  pv.classList.remove('on');
  pv.setAttribute('aria-hidden', 'true');
  document.body.style.overflow = '';
  $('.app')?.removeAttribute('inert');
  $('#pvStage').innerHTML = '';
}

/* ---------------- 上传 ---------------- */

const CHUNK = 8 * 1024 * 1024;
const canSlice = !!(window.File && File.prototype.slice && window.Blob && Blob.prototype.slice);

function putChunk(id, off, blob, onProgress) {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open('PUT', `/api/upload/${id}?off=${off}`);
    xhr.upload.onprogress = e => onProgress && onProgress(e.loaded);
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) resolve(JSON.parse(xhr.responseText));
      else reject(new Error('上传失败'));
    };
    xhr.onerror = () => reject(new Error('网络中断'));
    xhr.send(blob);
  });
}

async function upload(files) {
  // 根目录上传落到电脑的「接收位置」，共享目录内上传落回该目录。
  const sid = M.cwd.sid || '__inbox';
  const rel = M.cwd.sid ? M.cwd.rel : '';
  for (const f of files) {
    const task = { name: f.name, size: f.size, sent: 0, state: '上传中' };
    M.tasks.unshift(task);
    renderTasks();
    try {
      const init = await api('/api/upload/init', {
        method: 'POST',
        body: JSON.stringify({ sid, rel, name: f.name, size: f.size }),
      });
      if (canSlice && f.size > CHUNK) {
        let off = 0;
        while (off < f.size) {
          const blob = f.slice(off, Math.min(off + CHUNK, f.size));
          const base = off;
          await putChunk(init.id, off, blob, loaded => {
            task.sent = base + loaded;
            renderTasks();
          });
          off += blob.size;
          task.sent = off;
          renderTasks();
        }
      } else {
        const xhr = new XMLHttpRequest();
        await new Promise((res, rej) => {
          xhr.open('POST', `/api/upload/simple?sid=${encodeURIComponent(sid)}&rel=${encodeURIComponent(rel)}&name=${encodeURIComponent(f.name)}`);
          xhr.upload.onprogress = e => { task.sent = e.loaded; renderTasks(); };
          xhr.onload = () => (xhr.status < 300 ? res() : rej(new Error('上传失败')));
          xhr.onerror = () => rej(new Error('网络中断'));
          xhr.send(f);
        });
      }
      if (canSlice && f.size > CHUNK) {
        await api(`/api/upload/${init.id}/done`, { method: 'POST', body: JSON.stringify({}) });
      }
      task.sent = f.size;
      task.state = '完成';
    } catch (e) {
      task.state = '失败';
      toast(f.name + '：' + e.message);
    }
    renderTasks();
  }
  toast(M.cwd.sid
    ? `已上传 ${files.length} 个文件到「${M.cwd.rel || M.cwd.name}」`
    : `已上传 ${files.length} 个文件，保存在电脑的接收位置`);
  refresh();
}

/* ---------------- 传输 ---------------- */

function renderTasks() {
  const box = $('#txListW');
  if (!box) return;
  if (!M.tasks.length) {
    box.innerHTML = `<div class="empty-state">本次连接还没有传输记录</div>`;
    return;
  }
  box.innerHTML = M.tasks.map(t => `<div class="titem ${t.state === '上传中' ? '' : 'done'}">
    <div class="meta" style="flex:1;min-width:0">
      <div class="nm">${esc(t.name)}</div>
      <div class="sub">${fmtBytes(t.sent)} / ${fmtBytes(t.size)} · ${t.state}</div>
    </div>
    ${t.state === '完成' ? icon('check', 'ok') : ''}
  </div>`).join('');
}

/* ---------------- 文字 ---------------- */

function renderTexts() {
  const ul = $('#webNotes');
  if (!ul) return;
  ul.innerHTML = M.texts.length
    ? M.texts.map(t => `<li class="note">
        <p>${esc(t.body)}</p>
        <span class="m">${t.side === 'web' ? '我' : '电脑'} · ${new Date(t.at * 1000).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })}</span>
        <button class="iconbtn" data-copy="${t.id}" aria-label="复制">${icon('copy')}</button>
      </li>`).join('')
    : `<li class="note empty-row"><p>暂无内容</p></li>`;
  $$('[data-copy]').forEach(b => b.addEventListener('click', async () => {
    const t = M.texts.find(x => x.id === b.dataset.copy);
    if (!t) return;
    try { await copyText(t.body); toast('已复制'); } catch (e) { toast('复制失败'); }
  }));
}

/* ---------------- 数据 ---------------- */

async function loadRoot() {
  const [shares, outbox] = await Promise.all([
    api('/api/shares'),
    api('/api/outbox'),
  ]);
  M.shares = shares.items || [];
  M.outbox = outbox.entries || [];
  M.outboxCount = M.outbox.length;
  M.keepDays = outbox.keepDays || 7;
  setFileCount(`共享 · ${M.shares.length} 个目录 · ${M.outbox.length} 个刚共享`);
  const crumb = $('#p-files .crumb');
  if (crumb) crumb.textContent = '文件';
  renderFiles();
}

async function refresh() {
  if (M.cwd.sid) await enter(M.cwd.sid, M.cwd.rel, M.cwd.name);
  else await loadRoot();
}

async function loadTexts() {
  const d = await api('/api/text');
  M.texts = d.items || [];
  renderTexts();
}

async function loadSession() {
  const s = await api('/api/session');
  const ident = $('.ident');
  if (!ident) return;
  const host = $('.n', ident);
  if (host) host.textContent = s.host;
  const meta = $('.m', ident);
  if (meta) meta.innerHTML = `<span class="dot"></span>已连接 · ${s.ip}`;
  $$('.brandline').forEach(b => { b.textContent = 'Relay'; });
  const lbl = $('.card .lbl');
  if (lbl) lbl.textContent = '发送到 ' + s.host;
}

/* ---------------- 事件 ---------------- */

function connectEvents() {
  const es = new EventSource('/api/events');
  es.onmessage = ev => {
    let msg;
    try { msg = JSON.parse(ev.data); } catch (e) { return; }
    if (msg.type === 'text' || msg.type === 'text-remove') loadTexts();
    if (msg.type === 'files' || msg.type === 'shares') refresh().catch(() => {});
  };
}

/* ---------------- 绑定 ---------------- */

function bind() {
  $$('.tabbtn').forEach(b => b.addEventListener('click', () => {
    $$('.tabbtn').forEach(x => x.classList.toggle('on', x === b));
    $$('.pane').forEach(p => p.classList.toggle('on', p.id === 'p-' + b.dataset.tab));
    document.querySelector('.main').dataset.tab = b.dataset.tab;
    document.querySelector('.rail')?.classList.toggle('is-text', b.dataset.tab !== 'files');
  }));

  $('#themeBtn')?.addEventListener('click', toggleTheme);
  $('#themeBtnWide')?.addEventListener('click', toggleTheme);

  $('#selBtn')?.addEventListener('click', toggleSelect);
  $('#selCancel')?.addEventListener('click', () => { toggleSelect(); });

  $('#selDownload')?.addEventListener('click', () => {
    const sid = M.cwd.sid || '__outbox';
    const items = Array.from(M.picked).map(k => k.split('|')[0]);
    items.forEach((rel, i) => {
      setTimeout(() => {
        const a = document.createElement('a');
        a.href = `/api/download?sid=${encodeURIComponent(sid)}&rel=${encodeURIComponent(rel)}`;
        a.download = '';
        document.body.appendChild(a);
        a.click();
        a.remove();
      }, i * 400);
    });
    toast(`开始下载 ${items.length} 个文件`);
  });

  $('#p-files .crumb')?.addEventListener('click', () => {
    if (M.cwd.sid) back();
  });

  $('#uploadBtn')?.addEventListener('click', () => {
    const inp = document.createElement('input');
    inp.type = 'file';
    inp.multiple = true;
    inp.onchange = () => { if (inp.files.length) upload(Array.from(inp.files)); };
    inp.click();
  });

  $('#newFolder')?.addEventListener('click', async () => {
    if (!M.cwd.sid) { toast('请先进入一个可写目录'); return; }
    const name = prompt('文件夹名称');
    if (!name) return;
    try {
      await api('/api/mkdir', { method: 'POST', body: JSON.stringify({ sid: M.cwd.sid, rel: M.cwd.rel, name }) });
      refresh();
      toast('已新建');
    } catch (e) { toast(e.message); }
  });

  $('#webSend')?.addEventListener('click', async () => {
    const box = $('#webText');
    const body = box.value.trim();
    if (!body) return;
    try {
      await api('/api/text', { method: 'POST', body: JSON.stringify({ body }) });
      box.value = '';
      loadTexts();
    } catch (e) { toast(e.message); }
  });

  $('#disconnect')?.addEventListener('click', doLogout);
  $('#disconnectWide')?.addEventListener('click', doLogout);

  $('#pvClose')?.addEventListener('click', closePreview);
  document.addEventListener('keydown', e => { if (e.key === 'Escape') closePreview(); });

  $('#loginGo')?.addEventListener('click', submitCode);
  $('#loginCode')?.addEventListener('keydown', e => { if (e.key === 'Enter') submitCode(); });
  $('#loginCode')?.addEventListener('input', e => {
    const v = e.target.value.replace(/\D/g, '').slice(0, 6);
    e.target.value = v.length > 3 ? v.slice(0, 3) + ' ' + v.slice(3) : v;
  });

  // 拖拽上传
  const app = $('.app');
  if (app) {
    app.addEventListener('dragover', e => { e.preventDefault(); $('#drop')?.classList.add('on'); });
    app.addEventListener('dragleave', e => { if (!e.relatedTarget) $('#drop')?.classList.remove('on'); });
    app.addEventListener('drop', e => {
      e.preventDefault();
      $('#drop')?.classList.remove('on');
      if (e.dataTransfer.files.length) upload(Array.from(e.dataTransfer.files));
    });
  }
}

async function submitCode() {
  const raw = $('#loginCode').value.replace(/\s/g, '');
  if (raw.length !== 6) { $('#loginErr').textContent = '请输入 6 位配对码'; return; }
  try {
    await api('/api/auth/pair', { method: 'POST', body: JSON.stringify({ code: raw }) });
    history.replaceState(null, '', location.pathname + location.search);
    $('#login').hidden = true;
    boot();
  } catch (e) {
    $('#loginErr').textContent = e.message;
    $('#loginCode').value = '';
  }
}

async function doLogout() {
  try { await api('/api/logout', { method: 'POST' }); } catch (e) { /* ignore */ }
  location.href = '/p';
}

/* ---------------- 启动 ---------------- */

let bound = false;

async function boot() {
  applyTheme(localStorage.getItem(TK) || 'system');
  if (!bound) { bind(); bound = true; }
  const ok = await authenticate();
  if (!ok) return;
  $('#login').hidden = true;
  await loadSession();
  await loadRoot();
  await loadTexts();
  renderTasks();
  connectEvents();
  setInterval(() => { if (M.cwd.sid) refresh().catch(() => {}); }, 30000);
}

boot();
