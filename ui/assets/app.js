/* Relay 桌面端 */

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => Array.from(r.querySelectorAll(s));

const S = {
  cfg: {},
  devices: [],
  texts: [],
  hist: [],
  sends: new Map(),
  samples: [],
  filter: 'all',
  pairLeft: 0,
  ready: false,
};

/* ---------------- 基础 ---------------- */

async function api(path, opt = {}) {
  const res = await fetch(path, {
    headers: opt.body ? { 'content-type': 'application/json' } : undefined,
    ...opt,
  });
  const text = await res.text();
  let data = null;
  try { data = text ? JSON.parse(text) : null; } catch (e) { data = { error: text }; }
  if (!res.ok) throw new Error(tm((data && data.error) || '请求失败'));
  return data;
}

let toastTimer = 0;
function toast(msg) {
  const el = $('#toast');
  $('#toastText').textContent = tm(msg);
  el.classList.add('on');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove('on'), 2200);
}

function fmtBytes(n) {
  if (!n) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0, v = n;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return (i === 0 ? v : v.toFixed(v >= 100 ? 0 : 1)) + ' ' + u[i];
}

/// 传输耗时：不足 1 毫秒单独表述，避免出现 0。
function fmtMs(ms) {
  if (!ms) return t('<1 毫秒');
  if (ms < 1000) return t('{n} 毫秒', { n: ms });
  return t('{n} 秒', { n: ms < 10000 ? (ms / 1000).toFixed(1) : Math.round(ms / 1000) });
}

/// 会话时长：按量级取舍单位。
function span(sec) {
  if (sec < 60) return t('不到 1 分钟');
  if (sec < 3600) return t('{n} 分钟', { n: Math.floor(sec / 60) });
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  return m ? t('{h} 小时 {m} 分', { h, m }) : t('{h} 小时', { h });
}

function ago(sec) {
  if (sec < 60) return t('刚刚');
  if (sec < 3600) return t('{n} 分钟前', { n: Math.floor(sec / 60) });
  if (sec < 86400) return t('{n} 小时前', { n: Math.floor(sec / 3600) });
  return t('{n} 天前', { n: Math.floor(sec / 86400) });
}

function clock(ts) {
  if (!ts) return '—';
  const d = new Date(ts * 1000);
  const now = new Date();
  const hm = String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0');
  if (d.toDateString() === now.toDateString()) return t('今天 {v}', { v: hm });
  return (d.getMonth() + 1) + '-' + String(d.getDate()).padStart(2, '0');
}

function icon(id, size = 15) {
  return `<svg class="i" width="${size}" height="${size}"><use href="#i-${id}"/></svg>`;
}

/* ---------------- 主题 ---------------- */

const THEME_KEY = 'relay.theme';

function applyTheme(mode) {
  const dark = mode === 'dark' ||
    (mode === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  const ico = $('#themeIcon');
  const icon = mode === 'system' ? 'monitor' : mode === 'dark' ? 'moon' : 'sun';
  if (ico) ico.innerHTML = `<use href="#i-${icon}"/>`;
  const btn = $('#themeBtn');
  if (btn) {
    const label = { system: t('跟随系统'), light: t('浅色'), dark: t('深色') }[mode] || t('跟随系统');
    btn.title = ta('主题：{v}', { v: label });
    btn.setAttribute('aria-label', ta('主题：{v}', { v: label }));
  }
  $$('[data-theme-set]').forEach(b => b.classList.toggle('is-on', b.dataset.themeSet === mode));
}

function setTheme(mode, persist = true) {
  localStorage.setItem(THEME_KEY, mode);
  applyTheme(mode);
  if (persist && S.cfg.theme !== undefined) {
    S.cfg.theme = mode;
    api('/api/admin/settings', { method: 'PUT', body: JSON.stringify({ theme: mode }) }).catch(() => {});
  }
}

/* ---------------- 语言 ---------------- */

const LANG_KEY = 'relay.lang';

/// 英文文案：键是界面源码里的中文原文，改文案时同步改键，不必再维护一套键名。
/// 值为函数时用于单复数等需要看参数的场合。
/// 新增界面文案时在这里补一条即可；没补的文案英文界面下保持中文，不会报错。
const EN = {
  // 侧栏与窗口
  '连接': 'Connect',
  '传输': 'Transfers',
  '文字': 'Text',
  '共享': 'Shared',
  '设置': 'Settings',
  '关于': 'About',
  '局域网运行中': 'Running on LAN',
  '服务已停止': 'Service stopped',
  '0 台设备': '0 devices',
  '0 台': '0 devices',
  '台设备': v => (v.n === 1 ? 'device' : 'devices'),
  '{n} 台设备': v => (v.n === 1 ? '1 device' : v.n + ' devices'),

  // 连接
  '同一 Wi-Fi、局域网或手机热点下的设备均可访问': 'Devices on the same Wi-Fi, LAN, or phone hotspot can connect',
  '停止服务': 'Stop service',
  '开启服务': 'Start service',
  '扫码连接': 'Scan to connect',
  '刷新二维码': 'Refresh QR code',
  '未检测到局域网地址': 'No LAN address detected',
  '连上 Wi-Fi 或网线后再刷新': 'Connect to Wi-Fi or Ethernet, then refresh',
  '扫描后自动验证': 'Verified automatically after scanning',
  '连上局域网后自动生成': 'Generated once a LAN is available',
  '未获取到局域网地址': 'No LAN address',
  '未连接网络': 'Not connected',
  '配对码': 'Pairing code',
  '扫码直连': 'Scanned link',
  '访问地址': 'Address',
  '刷新': 'Refresh',
  '复制': 'Copy',
  '未检测到局域网地址。请确认已连接 Wi-Fi 或网线后刷新。': 'No LAN address detected. Make sure Wi-Fi or Ethernet is connected, then refresh.',
  '已连接': 'Connected',
  '还没有设备连接': 'No devices connected yet',
  '断开': 'Disconnect',
  '进行中': 'In progress',
  '全部记录': 'All transfers',
  '没有正在进行的传输': 'No transfers in progress',
  '其他设备暂时无法连接这台电脑。开启后二维码与配对码会重新生成。': 'Other devices can’t reach this computer right now. Starting the service regenerates the QR code and pairing code.',

  // 传输
  '本次会话': 'This session',
  '本次会话 {v}': 'This session · {v}',
  '清除已完成': 'Clear completed',
  '发送文件': 'Send files',
  '吞吐': 'Throughput',
  '最近 60 秒 · MB/s': 'Last 60 seconds · MB/s',
  '发送': 'Send',
  '已发送': 'Sent',
  '已接收': 'Received',
  '暂无传输': 'No traffic yet',
  '{n} 项': v => (v.n === 1 ? '1 item' : v.n + ' items'),
  '0 项': '0 items',
  '7 天': '7 days',
  '版本 0.9.11 · 开源许可': 'Version 0.9.11 · Open-source licenses',
  '{v}：{msg}': '{v}: {msg}',
  '记录': 'History',
  '全部': 'All',
  '已完成': 'Completed',
  '失败': 'Failed',
  '名称': 'Name',
  '设备': 'Device',
  '大小': 'Size',
  '用时': 'Duration',
  '状态': 'Status',
  '暂无记录': 'No records yet',
  '发送 · 暂存': 'Sending · Staged',
  '暂存 · {n} 天': 'Staged · {n} days',
  '已共享': 'Shared',
  '等待中': 'Waiting',
  '{n} 秒': '{n} s',
  '{n} 毫秒': '{n} ms',
  '<1 毫秒': '<1 ms',
  '不到 1 分钟': 'under a minute',
  '{n} 分钟': '{n} min',
  '{h} 小时 {m} 分': '{h} h {m} min',
  '{h} 小时': '{h} h',
  '刚刚': 'just now',
  '{n} 分钟前': '{n} min ago',
  '{n} 小时前': '{n} hr ago',
  '{n} 天前': '{n} days ago',
  '今天': 'Today',
  '今天 {v}': 'Today {v}',

  // 文字
  '在设备之间发送纯文本': 'Send plain text between devices',
  '清空记录': 'Clear history',
  '输入文字': 'Type a message',
  '还没有发出内容': 'Nothing sent yet',
  '还没有收到内容': 'Nothing received yet',
  '删除': 'Delete',

  // 共享
  '浏览器端可见的目录，以及上传文件的保存位置': 'Folders visible to browsers, and where uploads are saved',
  '添加目录': 'Add folder',
  '共享目录': 'Shared folders',
  '浏览器端只列出这里添加的目录，其他位置不可见。可写目录允许上传、新建文件夹与删除。': 'Browsers only see the folders added here; everything else stays hidden. Writable folders allow uploads, new folders and deletion.',
  '路径': 'Path',
  '权限': 'Access',
  '文件': 'Files',
  '修改时间': 'Modified',
  '还没有共享目录': 'No shared folders yet',
  '添加一个文件夹，浏览器端才能看到里面的内容。': 'Add a folder so browsers can see what’s inside.',
  '{n} 个 · {v}': '{n} folders · {v}',
  '{n} 个目录 · {m} 可写': '{n} folders · {m} writable',
  '可写': 'Read/write',
  '只读': 'Read-only',
  '接收位置': 'Receive location',
  '打开': 'Open',
  '更改': 'Change',
  '浏览器上传的文件保存到这里。': 'Files uploaded from browsers are saved here.',
  '可用空间': 'Free space',
  '重名文件': 'Name conflicts',
  '完整性校验': 'Integrity check',
  '保留两者': 'Keep both',
  '保留两者（追加序号）': 'Keep both (add number)',
  '覆盖': 'Overwrite',
  '跳过': 'Skip',
  '关闭': 'Off',
  '浏览器端权限': 'Browser permissions',
  '对上述共享目录生效。': 'Applies to the shared folders above.',
  '上传到可写目录': 'Upload to writable folders',
  '删除文件': 'Delete files',
  '新建文件夹': 'Create folders',
  '单文件上限': 'Max file size',
  '不限': 'Unlimited',
  '发送暂存': 'Send staging',
  '打开目录': 'Open folder',
  '清空': 'Clear',
  '「发送文件」选中的文件暂存于此，浏览器端「刚共享」可见。': 'Files picked with “Send files” are staged here and show up under “Just shared” in the browser.',
  '保留': 'Keep',
  '当前占用': 'In use',
  '上限': 'Limit',
  '过期': 'Expiry',
  '天': 'days',
  '{n} 天': '{n} days',
  '自动清理': 'Auto-cleanup',

  // 设置
  '外观': 'Appearance',
  '主题': 'Theme',
  '语言': 'Language',
  '跟随系统': 'Follow system',
  '浅色': 'Light',
  '深色': 'Dark',
  '常规': 'General',
  '设备名称': 'Device name',
  '显示在连接页与浏览器端顶部，回车确认': 'Shown on the Connect page and at the top of the web client; press Enter to confirm',
  '启动时开启服务': 'Start service on launch',
  '服务状态': 'Service status',
  '关闭后其他设备无法连接，本机界面仍可用': 'When off, other devices can’t connect; this window keeps working',
  '关闭窗口后驻留托盘': 'Keep running in the tray after closing the window',
  '传输完成通知': 'Transfer notifications',
  '收发完成后在系统通知区提示文件名与来源设备': 'Show a system notification with the file name and source device when a transfer finishes',
  '网络': 'Network',
  '监听端口': 'Listening port',
  '端口范围 1024–65535，回车确认': 'Range 1024–65535, press Enter to confirm',
  '端口需在 1024–65535 之间': 'Port must be between 1024 and 65535',
  '本机地址': 'Local address',
  '端口被占用时自动选择空闲端口': 'Pick a free port automatically when the chosen one is taken',
  '安全': 'Security',
  '配对码有效期': 'Pairing code lifetime',
  '5 分钟': '5 min',
  '10 分钟': '10 min',
  '30 分钟': '30 min',
  '配对码错误上限': 'Wrong-code limit',
  '超限后当前配对码作废，需刷新': 'The current code is voided once exceeded; refresh to get a new one',
  '5 次': '5 tries',
  '3 次': '3 tries',
  '10 次': '10 tries',
  '空闲会话超时': 'Idle session timeout',
  '不超时': 'Never',
  '全部会话': 'All sessions',
  '断开全部': 'Disconnect all',
  '存储': 'Storage',
  '数据目录': 'Data folder',
  '配置、传输历史与日志，位于程序目录内': 'Config, transfer history and logs, inside the program folder',
  '默认在程序目录内，可改到其他磁盘': 'Inside the program folder by default; can be moved to another disk',
  '暂存保留': 'Keep staging',
  '到期后删除，浏览器端不再显示': 'Deleted when it expires; no longer shown to browsers',
  '1 天': '1 day',
  '3 天': '3 days',
  '30 天': '30 days',
  '永久': 'Forever',
  '暂存上限': 'Staging limit',
  '超出后删除最旧的文件': 'The oldest files are deleted when exceeded',
  '程序目录不可写时（例如安装在 Program Files），数据与暂存改用 %APPDATA%\\Relay。': 'If the program folder is not writable (for example when installed in Program Files), data and staging move to %APPDATA%\\Relay.',
  '接收': 'Receiving',
  '传输后校验': 'Verify after transfer',
  'SHA-256，校验失败的文件会被丢弃': 'SHA-256; files that fail the check are discarded',
  '关于 Relay': 'About Relay',
  '版本 {v}': 'Version {v}',

  // 关于
  '平台': 'Platform',
  '构建目标': 'Build target',
  '运行时': 'Runtime',
  '许可': 'License',
  '开源组件': 'Open-source components',
  '字体': 'Fonts',
  '可变字重': 'Variable',
  '已按 GB2312 全集子集化，字形未改动。': 'Subset to the full GB2312 range; glyphs unchanged.',

  // 提示语
  '请求失败': 'Request failed',
  '分片上传失败': 'Chunk upload failed',
  '网络中断': 'Network interrupted',
  '服务已开启': 'Service started',
  '配对码已刷新': 'Pairing code refreshed',
  '二维码已刷新，旧链接失效': 'QR code refreshed; old links no longer work',
  '访问地址已刷新': 'Address refreshed',
  '仍未检测到局域网地址': 'Still no LAN address detected',
  '还没有可用的访问地址': 'No address available yet',
  '地址已复制': 'Address copied',
  '复制失败': 'Copy failed',
  '已复制': 'Copied',
  '已断开': 'Disconnected',
  '已断开全部会话': 'All sessions disconnected',
  '已移除': 'Removed',
  '已清除记录': 'History cleared',
  '已清空文字记录': 'Messages cleared',
  '已清空发送暂存': 'Send staging cleared',
  '这条记录没有对应的本机文件': 'No local file for this record',
  '暂存位置已更新': 'Staging location updated',
  '端口改为 {n}，重启后生效': 'Port set to {n}; takes effect after restart',
  '已添加 {v}': 'Added {v}',
  '接收位置改为 {v}': 'Receive location set to {v}',
  '发送暂存改为 {v}': 'Send staging set to {v}',
  '已共享 {n} 个文件，浏览器端「刚共享」可见': v => (v.n === 1 ? 'Shared 1 file — see “Just shared” in the browser' : `Shared ${v.n} files — see “Just shared” in the browser`),
  '无法连接本地服务': 'Cannot reach the local service',
};

/// 属性文案单独一张表：同一个词作按钮文字与作提示语时译法可能不同（例如「关闭」）。
const EN_ATTR = {
  '切换主题': 'Switch theme',
  '最小化': 'Minimize',
  '最大化': 'Maximize',
  '关闭': 'Close',
  '主导航': 'Main navigation',
  '连接': 'Connect',
  '传输': 'Transfers',
  '文字': 'Text',
  '共享': 'Shared',
  '关于': 'About',
  '输入文字': 'Type a message',
  '设置': 'Settings',
  '已连接设备': 'Connected devices',
  '连接二维码': 'Connection QR code',
  '刷新配对码': 'Refresh pairing code',
  '单文件上限': 'Max file size',
  '配对码有效期': 'Pairing code lifetime',
  '配对码错误上限': 'Wrong-code limit',
  '空闲会话超时': 'Idle session timeout',
  '设备名称': 'Device name',
  '监听端口': 'Listening port',
  '发送暂存位置': 'Staging location',
  '暂存保留时间': 'Staging retention',
  '暂存上限': 'Staging limit',
  '重名文件处理': 'Name conflict handling',
  '取消': 'Cancel',
  '复制': 'Copy',
  '删除': 'Delete',
  '打开位置': 'Show in File Explorer',
  '打开目录': 'Open folder',
  '移除': 'Remove',
  '主题：{v}': 'Theme: {v}',
};

/// 后端提示语（服务端未做多语言），按原文查表，认不出的原样显示。
const EN_MSG = {
  '目录不存在': 'Folder not found',
  '该目录已添加': 'That folder is already shared',
  '未选择目录': 'No folder selected',
  '路径为空': 'Path is empty',
  '无法打开资源管理器': 'Could not open File Explorer',
  '需要先连接': 'Please connect first',
  '仅本机可操作': 'Only available on the host computer',
  '服务未开启': 'Service is off',
  '密钥不正确': 'Invalid key',
  '配对码不正确或已过期': 'Pairing code is wrong or has expired',
  '路径不合法': 'Invalid path',
  '共享目录不存在': 'Shared folder not found',
  '文件不存在': 'File not found',
  '不能下载目录': 'Cannot download a folder',
  '目录无法预览': 'Folder cannot be previewed',
  '文件过大，请下载后查看': 'File is too large — download it to view',
  '已关闭新建文件夹': 'Creating folders is disabled',
  '该目录为只读': 'This folder is read-only',
  '已关闭删除': 'Deleting is disabled',
  '不能删除目录本身': 'The folder itself cannot be deleted',
  '文件或目录不存在': 'File or folder not found',
  '没有访问权限': 'Permission denied',
  '同名文件或目录已存在': 'A file or folder with that name already exists',
  '内容为空': 'Content is empty',
  '文字过长': 'Text is too long',
  '超过单文件大小上限': 'Exceeds the per-file size limit',
  '同名文件已存在': 'A file with that name already exists',
  '上传任务不存在': 'Upload task not found',
  '文件不完整，请重试': 'Incomplete upload — please try again',
  '校验失败，文件已丢弃': 'Checksum failed — file discarded',
  '这台电脑': 'This computer',
  '浏览器': 'Browser',
};

let LANG = 'zh';

const TEXT_ORIG = new Map(); // 文本节点 → 中文原文
const ATTR_ORIG = new Map(); // 元素 → { 属性名: 中文原文 }
const HARD_SKIP = /^(SCRIPT|STYLE)$/; // 整棵跳过
const NO_DESCEND = /^TEXTAREA$/; // 只处理属性，不进正文

function fill(s, vars) {
  if (!vars) return s;
  return s.replace(/\{(\w+)\}/g, (m, k) => (vars[k] === undefined ? m : String(vars[k])));
}

/// 取当前语言的文案：键就是中文原文，英文缺失时退回中文。
function t(zh, vars) {
  if (LANG === 'en') {
    const v = EN[zh];
    if (v !== undefined) return fill(String(typeof v === 'function' ? v(vars || {}) : v), vars);
  }
  return fill(zh, vars);
}

/// 属性文案（title / placeholder / aria-label / alt）。
function ta(zh, vars) {
  if (LANG === 'en') {
    const v = EN_ATTR[zh];
    if (v !== undefined) return fill(v, vars);
  }
  return fill(zh, vars);
}

/// 服务端提示语。
function tm(msg) {
  const s = String(msg == null ? '' : msg);
  if (LANG !== 'en') return s;
  if (EN_MSG[s]) return EN_MSG[s];
  if (typeof EN[s] === 'string') return EN[s];
  const m = s.match(/^操作失败：(.+)$/);
  return m ? 'Operation failed: ' + m[1] : s;
}

/// 保留节点原有的首尾空白，只替换正文。
function setNode(n, prev, str) {
  const lead = prev.match(/^\s*/)[0];
  const trail = prev.match(/\s*$/)[0];
  n.nodeValue = lead + str + trail;
}

/// 静态文案就地翻译：文字仍写在 html 里，切语言时按原文查表替换。
/// 动态列表由渲染函数用 t() 生成，两者互不影响。
/// 同形不同义（如「发送 / 已发送」）的文案在 html 上用 data-i18n 指定键。
function translateDom(root) {
  Array.from(root.childNodes).forEach(n => {
    if (n.nodeType === 3) {
      const prev = TEXT_ORIG.has(n) ? TEXT_ORIG.get(n) : n.nodeValue;
      const key = prev.trim();
      if (!key) return;
      const v = EN[key];
      if (v === undefined) return;
      TEXT_ORIG.set(n, prev);
      const en = typeof v === 'function' ? v({}) : v;
      setNode(n, prev, LANG === 'en' ? String(en) : key);
    } else if (n.nodeType === 1 && !HARD_SKIP.test(n.tagName)) {
      const box = ATTR_ORIG.get(n) || {};
      ['title', 'placeholder', 'aria-label', 'alt'].forEach(a => {
        if (!n.hasAttribute(a)) return;
        const prev = a in box ? box[a] : n.getAttribute(a);
        const key = prev.trim();
        const v = EN_ATTR[key];
        if (v === undefined) return;
        box[a] = prev;
        n.setAttribute(a, LANG === 'en' ? fill(v, {}) : key);
      });
      ATTR_ORIG.set(n, box);
      if (NO_DESCEND.test(n.tagName)) return;
      translateDom(n);
      // data-i18n 指定本元素正文用的键，处理「发送 / 已发送」这类同形不同义的文案
      const forced = n.dataset.i18n;
      if (forced && EN[forced] !== undefined) {
        const txt = Array.from(n.childNodes).find(c => c.nodeType === 3 && c.nodeValue.trim());
        if (txt) {
          const prev = TEXT_ORIG.has(txt) ? TEXT_ORIG.get(txt) : txt.nodeValue;
          TEXT_ORIG.set(txt, prev);
          const en = typeof EN[forced] === 'function' ? EN[forced]({}) : EN[forced];
          setNode(txt, prev, LANG === 'en' ? String(en) : prev.trim());
        }
      }
    }
  });
}

function paintLangSeg() {
  $$('[data-lang-set]').forEach(b => b.classList.toggle('is-on', b.dataset.langSet === LANG));
}

/// 只切换当前已渲染的界面，不做数据加载。
function applyLang(lang) {
  LANG = lang === 'en' ? 'en' : 'zh';
  document.documentElement.lang = LANG === 'en' ? 'en' : 'zh-CN';
  translateDom(document.body);
  paintLangSeg();
}

function setLang(lang, persist = true) {
  applyLang(lang);
  localStorage.setItem(LANG_KEY, LANG);
  if (!persist) return;
  if (S.cfg.language !== undefined) S.cfg.language = LANG;
  // 动态文案由渲染函数生成，切换后整屏重画一遍
  if (S.ready) {
    renderSettings();
    renderDevices();
    renderSends();
    renderHist();
    renderTexts();
    renderShares();
    loadStats().catch(() => {});
  }
  if (S.cfg.language !== undefined) {
    api('/api/admin/settings', { method: 'PUT', body: JSON.stringify({ language: LANG }) }).catch(() => {});
  }
}

/* ---------------- 路由 ---------------- */

const VIEWS = ['connect', 'transfers', 'text', 'shared', 'settings', 'about'];

function go(name) {
  if (!VIEWS.includes(name)) name = 'connect';
  $$('.view').forEach(v => v.classList.toggle('is-on', v.id === 'v-' + name));
  $$('.nav-item').forEach(b => b.classList.toggle('is-on', b.dataset.go === name));
  $('#main').scrollTop = 0;
  if (location.hash.slice(1) !== name) history.replaceState(null, '', '#' + name);
}

window.addEventListener('hashchange', () => go(location.hash.slice(1)));

/* ---------------- 渲染：设备 ---------------- */

function renderDevices() {
  const list = $('#devList');
  const n = S.devices.length;
  $$('[data-dev-count]').forEach(el => el.innerHTML = `<b>${n}</b> ${t('台设备', { n })}`);
  setText('#sideDevices', t('{n} 台设备', { n }));
  $$('[data-session-count]').forEach(el => el.innerHTML = `<b>${n}</b> ${t('台设备', { n })}`);
  if (!n) {
    list.innerHTML = `<li class="dev empty-row"><span class="dev-id"><div class="m">${t('还没有设备连接')}</div></span></li>`;
    return;
  }
  list.innerHTML = S.devices.map(d => {
      const mobile = /iphone|android|ipad|pixel/i.test(d.name);
    return `<li class="dev">
      <span class="dev-ic">${icon(mobile ? 'phone' : 'monitor')}</span>
      <div class="dev-id">
        <div class="n">${esc(d.name)}</div>
        <div class="m">${esc(d.ip)} · ${d.method === 'key' ? t('扫码直连') : t('配对码')}</div>
      </div>
      <span class="dev-time">${ago(Math.floor(Date.now() / 1000) - d.last_seen)}</span>
      <button class="btn ghost sm" data-kick="${d.id}">${t('断开')}</button>
    </li>`;
  }).join('');
}

function setText(sel, v) {
  const el = typeof sel === 'string' ? $(sel) : sel;
  if (el) el.textContent = v;
}

function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

/* ---------------- 渲染：进行中 ---------------- */

function renderSends() {
  const all = Array.from(S.sends.values());
  const running = all.filter(x => !x.done);
  const list = $('#txList');
  setText('#txCount', t('{n} 项', { n: running.length }));
  if (!running.length) {
    list.innerHTML = `<li class="tx empty-row"><div><div class="tx-meta"><span>${t('没有正在进行的传输')}</span></div></div></li>`;
  } else {
    list.innerHTML = running.map(x => `<li class="tx">
      <div>
        <div class="tx-name">${icon('up')}<b>${esc(x.name)}</b></div>
        <div class="tx-meta"><span>${t('发送 · 暂存')}</span><span class="sep"></span><span class="mono">${fmtBytes(x.sent)} / ${fmtBytes(x.size)}</span></div>
      </div>
      <div class="tx-right">
        <span class="tx-stat">${x.speed ? fmtBytes(x.speed) + '/s · ' : ''}${x.left}</span>
        <button class="icon-btn sm" title="${ta('取消')}" data-cancel="${x.id}">${icon('x', 14)}</button>
      </div>
      <div class="bar"><i style="width:${Math.min(100, (x.sent / x.size) * 100).toFixed(1)}%"></i></div>
    </li>`).join('');
  }

  const card = $('#sendCard');
  const done = all.filter(x => x.done);
  card.hidden = done.length === 0;
  setText('#sendCount', t('{n} 项', { n: done.length }));
  $('#sendList').innerHTML = done.map(x => `<li class="tx">
    <div>
      <div class="tx-name">${icon('up')}<b>${esc(x.name)}</b></div>
      <div class="tx-meta"><span>${t('暂存 · {n} 天', { n: S.cfg.keepDays || 7 })}</span><span class="sep"></span><span class="mono">${fmtBytes(x.size)}</span><span class="sep"></span><span>${t('已共享')}</span></div>
    </div>
    <div class="tx-right"><span class="tx-note">${t(x.failed ? '失败' : '已完成')}</span></div>
    <div class="bar"><i style="width:100%"></i></div>
  </li>`).join('');
}

/* ---------------- 渲染：记录 ---------------- */

function renderHist() {
  const rows = S.hist.filter(h => {
    if (S.filter === 'ok') return h.ok;
    if (S.filter === 'fail') return !h.ok;
    if (S.filter === 'run') return false;
    return true;
  });
  const body = $('#histBody');
  if (!rows.length) {
    body.innerHTML = `<tr><td colspan="6" class="empty-cell">${t('暂无记录')}</td></tr>`;
    return;
  }
  body.innerHTML = rows.slice(0, 60).map(h => `<tr>
    <td><div class="fname">${icon(h.dir === 'up' ? 'down' : 'up')}${esc(h.name)}</div></td>
    <td>${esc(tm(h.device))}</td>
    <td class="r mono">${fmtBytes(h.size)}</td>
    <td class="r mono">${fmtMs(h.ms)}</td>
    <td>${h.ok ? `<span class="st ok"><i></i>${t('已完成')}</span>` : `<span class="st bad"><i></i>${t('失败')}</span>`}</td>
    <td><div class="row-actions"><button class="icon-btn sm" title="${ta('打开位置')}" data-reveal-path="${esc(h.path || '')}" data-name="${esc(h.name)}" data-dir="${esc(h.dir)}">${icon('folder', 14)}</button></div></td>
  </tr>`).join('');
}

/// 记录对应的本机路径：新记录带绝对路径，旧记录按目录配置加文件名推算。
function revealPath(el) {
  if (el.dataset.revealPath) return el.dataset.revealPath;
  const name = el.dataset.name || '';
  if (!name || el.dataset.dir !== 'up') return '';
  const base = S.cfg.recvDir || '';
  return base ? base.replace(/[\\/]+$/, '') + '\\' + name : '';
}

/* ---------------- 渲染：文字 ---------------- */

function renderTexts() {
  const sent = S.texts.filter(x => x.side === 'pc');
  const recv = S.texts.filter(x => x.side === 'web');
  setText('#noteCount', t('{n} 项', { n: S.texts.length }));

  const item = x => `<li class="note">
    <div class="note-body"><p>${esc(x.body)}</p></div>
    <div class="note-foot">
      <span class="m">${esc(tm(x.from))} · ${clock(x.at)}</span>
      <div class="row-actions">
        <button class="icon-btn sm" title="${ta('复制')}" data-copy-text="${x.id}">${icon('copy', 14)}</button>
        <button class="icon-btn sm" title="${ta('删除')}" data-del-text="${x.id}">${icon('trash', 14)}</button>
      </div>
    </div>
  </li>`;

  const sl = $('#sentList');
  if (sl) {
    sl.innerHTML = sent.length
      ? sent.slice(0, 40).map(item).join('')
      : `<li class="note empty-row"><div class="note-body"><p>${t('还没有发出内容')}</p></div></li>`;
  }
  const rl = $('#noteList');
  if (rl) {
    rl.innerHTML = recv.length
      ? recv.slice(0, 40).map(item).join('')
      : `<li class="note empty-row"><div class="note-body"><p>${t('还没有收到内容')}</p></div></li>`;
  }
}

/* ---------------- 渲染：共享 ---------------- */

function renderShares() {
  const body = $('#shareBody');
  const empty = $('#shareEmpty');
  const table = $('#shareTable');
  const shareCount = S.cfg.shareCount ?? 0;
  const writable = S.shareList ? S.shareList.filter(s => s.writable).length : 0;
  setText('#shareMeta', t('{n} 个 · {v}', { n: shareCount, v: fmtBytes(S.cfg.shareBytes || 0) }));
  setText('#permMeta', t('{n} 个目录 · {m} 可写', { n: shareCount, m: writable }));

  if (!S.shareList || !S.shareList.length) {
    body.innerHTML = '';
    if (table) table.hidden = true;
    empty.hidden = false;
    return;
  }
  if (table) table.hidden = false;
  empty.hidden = true;
  body.innerHTML = S.shareList.map(s => `<tr>
    <td><div class="fname">${icon('folder')}${esc(s.path)}</div></td>
    <td><span class="tag ${s.writable ? 'on' : ''}">${s.writable ? t('可写') : t('只读')}</span></td>
    <td class="r mono">${s.count ?? '—'}</td>
    <td class="r mono">${s.size ? fmtBytes(s.size) : '—'}</td>
    <td class="dt mono">${clock(s.mtime)}</td>
    <td><div class="row-actions">
      <button class="icon-btn sm" title="${ta('打开目录')}" data-reveal="${esc(s.path)}">${icon('external', 14)}</button>
      <button class="icon-btn sm" title="${ta('移除')}" data-unshare="${s.id}">${icon('x', 14)}</button>
    </div></td>
  </tr>`).join('');
}

/* ---------------- 渲染：设置 ---------------- */

function renderSettings() {
  const c = S.cfg;
  setText('#hostName', c.deviceName || 'RELAY');
  setText('#dataDirText', c.dataDir);
  setText('#buildText', t('版本 {v}', { v: c.version || '0.9.11' }));
  renderAddr();
  $$('[data-dev-count]').forEach(el => {});
  $$('[data-reveal="data"]').forEach(b => b.dataset.reveal = c.dataDir);
  $$('[data-reveal="outbox"]').forEach(b => b.dataset.reveal = c.outboxDir);
  $$('[data-reveal="recv"]').forEach(b => b.dataset.reveal = c.recvDir);

  setText('#outboxPathText', c.outboxDir);
  setText('#outboxSize', fmtBytes(c.outboxBytes || 0));
  setText('#recvPathText', c.recvDir);
  setText('#recvDirText', c.recvDir);
  setText('#freeSpace', c.freeSpace || '—');
  setText('#overwriteText', t(({ suffix: '保留两者（追加序号）', overwrite: '覆盖', skip: '跳过' })[c.overwrite] || '—'));
  setText('#verifyText', c.verify ? 'SHA-256' : t('关闭'));
  $$('[data-keep-val]').forEach(e => e.textContent = c.keepDays ? t('{n} 天', { n: c.keepDays }) : t('永久'));
  $$('[data-cap-val]').forEach(e => e.textContent = c.capGb ? c.capGb + ' GB' : t('不限'));

  if ($('#outboxInput') && document.activeElement !== $('#outboxInput')) {
    $('#outboxInput').value = c.outboxDir || '';
  }
  if ($('#portInput') && document.activeElement !== $('#portInput')) {
    $('#portInput').value = c.port;
  }

  // 所有 data-set 控件
  $$('[data-set]').forEach(el => {
    const key = el.dataset.set;
    if (!(key in c)) return;
    if (el.type === 'checkbox') el.checked = !!c[key];
    else if (document.activeElement !== el) el.value = c[key];
  });

  applyTheme(c.theme || 'system');
  applyLang(c.language || localStorage.getItem(LANG_KEY) || 'zh');
  renderService();
}

/* ---------------- 访问地址 ---------------- */

/// 取到可用地址才返回 URL，否则返回空串（不把 127.0.0.1 当结果展示）。
function addrUrl() {
  const c = S.cfg;
  if (!c.lanIp || c.lanOk === false || c.lanIp === '127.0.0.1' || c.lanIp === '0.0.0.0') return '';
  return `http://${c.lanIp}:${c.port}`;
}

function renderAddr() {
  const url = addrUrl();
  const el = $('#addrText');
  if (el) {
    el.textContent = url || t('未获取到局域网地址');
    el.classList.toggle('idle', !url);
    el.title = url || '';
  }
  const hint = $('#addrHint');
  if (hint) hint.hidden = !!url;
  const cp = $('#copyAddr');
  if (cp) cp.disabled = !url;
  const host = url ? `${S.cfg.lanIp}:${S.cfg.port}` : t('未连接网络');
  setText('#hostIp', host);
  setText('#lanIpText', url ? `${S.cfg.lanIp}:${S.cfg.port}` : '—');
  // 没有局域网地址时二维码指向 127.0.0.1，扫了也打不开，直接换成占位说明。
  const qr = $('#qrImg');
  const none = $('#qrNone');
  if (qr) qr.hidden = !url;
  if (none) none.hidden = !!url;
  setText('#qrCap', url ? t('扫描后自动验证') : t('连上局域网后自动生成'));
}

/// 网卡可能中途变化（插网线、连热点），静默重取一次。
async function syncAddr(verbose) {
  try {
    const c = await api('/api/admin/settings');
    const moved = c.lanIp !== S.cfg.lanIp || c.port !== S.cfg.port;
    S.cfg.lanIp = c.lanIp;
    S.cfg.port = c.port;
    S.cfg.lanOk = c.lanOk;
    renderAddr();
    if (moved) refreshQR();
    if (verbose) toast(addrUrl() ? t('访问地址已刷新') : t('仍未检测到局域网地址'));
  } catch (e) {
    if (verbose) toast(e.message);
  }
}

function renderService() {
  const on = !!S.cfg.online;
  const live = $('#svcLive');
  if (live) live.classList.toggle('is-off', !on);
  setText('#svcLiveText', on ? t('局域网运行中') : t('服务已停止'));
  const btn = $('#svcStop');
  if (btn) {
    btn.textContent = on ? t('停止服务') : t('开启服务');
    btn.classList.toggle('primary', !on);
  }
  const box = $('#connLive'); if (box) box.hidden = !on;
  const off = $('#connOff'); if (off) off.hidden = on;
  const tg = $('#svcToggle'); if (tg) tg.textContent = on ? t('停止服务') : t('开启服务');
}

async function setService(on) {
  try {
    S.cfg = await api('/api/admin/service', { method: 'POST', body: JSON.stringify({ on }) });
    renderSettings();
    if (on) { await loadPair(); refreshQR(); await loadDevices(); }
    toast(on ? t('服务已开启') : t('服务已停止'));
  } catch (e) { toast(e.message); }
}

/* ---------------- 二维码与配对码 ---------------- */

function refreshQR() {
  const img = $('#qrImg');
  if (img) img.src = '/api/qr?v=' + Date.now();
}

async function loadPair() {
  try {
    const p = await api('/api/pair');
    setText('#pairCode', p.code);
    S.pairLeft = p.left;
    updatePairTtl();
  } catch (e) { /* 静默 */ }
}

function updatePairTtl() {
  const el = $('#pairTtl');
  if (!el) return;
  const m = Math.floor(S.pairLeft / 60);
  const s = S.pairLeft % 60;
  el.textContent = String(m).padStart(2, '0') + ':' + String(s).padStart(2, '0');
}

/* ---------------- 发送文件 ---------------- */

const CHUNK = 8 * 1024 * 1024;

function putChunk(id, off, blob, onProgress) {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open('PUT', `/api/upload/${id}?off=${off}`);
    xhr.upload.onprogress = e => onProgress && onProgress(e.loaded);
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) resolve(JSON.parse(xhr.responseText));
      else reject(new Error((JSON.parse(xhr.responseText || '{}').error) || '分片上传失败'));
    };
    xhr.onerror = () => reject(new Error('网络中断'));
    xhr.send(blob);
  });
}

async function sendToOutbox(files) {
  for (const f of files) {
    const id = 'send-' + Math.random().toString(36).slice(2);
    const task = { id, name: f.name, size: f.size, sent: 0, speed: 0, left: t('等待中'), done: false, failed: false };
    S.sends.set(id, task);
    renderSends();
    try {
      const init = await api('/api/upload/init', {
        method: 'POST',
        body: JSON.stringify({ sid: '__outbox', rel: '', name: f.name, size: f.size }),
      });
      let off = 0;
      const t0 = Date.now();
      while (off < f.size) {
        const blob = f.slice(off, Math.min(off + CHUNK, f.size));
        const base = off;
        await putChunk(init.id, off, blob, loaded => {
          task.sent = base + loaded;
          const el = (Date.now() - t0) / 1000;
          task.speed = el > 0 ? task.sent / el : 0;
          const rest = task.size - task.sent;
          task.left = task.speed > 0 ? t('{n} 秒', { n: Math.ceil(rest / task.speed) }) : '—';
          renderSends();
        });
        off += blob.size;
        task.sent = off;
      }
      const sha = await sha256(f);
      await api(`/api/upload/${init.id}/done`, {
        method: 'POST',
        body: JSON.stringify({ sha256: sha }),
      });
      task.done = true;
      task.sent = f.size;
    } catch (e) {
      task.done = true;
      task.failed = true;
      toast(t('{v}：{msg}', { v: f.name, msg: e.message }));
    }
    renderSends();
  }
  if (files.length) toast(t('已共享 {n} 个文件，浏览器端「刚共享」可见', { n: files.length }));
  loadStats();
}

async function sha256(file) {
  if (!window.crypto?.subtle) return null;
  const buf = await file.arrayBuffer();
  const dig = await crypto.subtle.digest('SHA-256', buf);
  return Array.from(new Uint8Array(dig)).map(b => b.toString(16).padStart(2, '0')).join('');
}

/* ---------------- 图表 ---------------- */

let lastNet = 0;

function sampleRate() {
  const net = (S.cfg._sent || 0) + (S.cfg._recv || 0);
  const d = Math.max(0, net - lastNet);
  lastNet = net;
  S.samples.push(d / 2 / 1048576);
  if (S.samples.length > 30) S.samples.shift();
  drawChart();
}

function drawChart() {
  const box = $('#chart');
  if (!box) return;
  const w = box.clientWidth || 640;
  const h = box.clientHeight || 200;
  const data = S.samples.length > 1 ? S.samples : [0, 0];
  const max = Math.max(0.5, ...data);
  const step = w / (data.length - 1);
  const pts = data.map((v, i) => [i * step, h - (v / max) * (h - 18) - 6]);
  let line = `M${pts[0][0].toFixed(1)},${pts[0][1].toFixed(1)}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[i], p1 = pts[i + 1];
    const cx = (p0[0] + p1[0]) / 2;
    line += ` C${cx.toFixed(1)},${p0[1].toFixed(1)} ${cx.toFixed(1)},${p1[1].toFixed(1)} ${p1[0].toFixed(1)},${p1[1].toFixed(1)}`;
  }
  const area = `${line} L${w},${h} L0,${h} Z`;
  const idle = Math.max(...data) < 0.01;
  if (idle) {
    // 无流量时只留一句说明，不画贴底的曲线。
    box.innerHTML = `<div class="chart-empty">${t('暂无传输')}</div>`;
    return;
  }
  box.innerHTML = `<svg width="100%" height="${h}" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">
    <defs><linearGradient id="gfill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="var(--accent)" stop-opacity=".16"/>
      <stop offset="1" stop-color="var(--accent)" stop-opacity="0"/>
    </linearGradient></defs>
    <path d="${area}" fill="url(#gfill)"/>
    <path d="${line}" fill="none" stroke="var(--accent)" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/>
  </svg>`;
}

/* ---------------- 数据加载 ---------------- */

async function loadSettings() {
  S.cfg = await api('/api/admin/settings');
  S.cfg._sent = S.cfg._sent || 0;
  renderSettings();
}

async function loadDevices() {
  const d = await api('/api/admin/devices');
  S.devices = d.items || [];
  renderDevices();
}

async function loadStats() {
  const d = await api('/api/admin/stats');
  S.hist = d.history || [];
  S.cfg._sent = d.sent;
  S.cfg._recv = d.recv;
  setText('#sentTotal', fmtBytes(d.sent || 0));
  setText('#recvTotal', fmtBytes(d.recv || 0));
  renderHist();
  const up = Math.floor(d.uptime);
  setText('#txSub', t('本次会话 {v}', { v: span(up) }));
}

async function loadTexts() {
  const d = await api('/api/text');
  S.texts = d.items || [];
  renderTexts();
}

async function loadShares() {
  const d = await api('/api/admin/shares');
  S.shareList = d.items || [];
  S.cfg.shareCount = S.shareList.length;
  S.cfg.shareBytes = S.shareList.reduce((a, s) => a + (s.size || 0), 0);
  renderShares();
}

async function loadAll() {
  await loadSettings();
  await Promise.all([loadDevices(), loadStats(), loadTexts(), loadShares(), loadPair()]);
  refreshQR();
  sampleRate();
}

/* ---------------- 事件流 ---------------- */

function connectEvents() {
  const es = new EventSource('/api/events');
  es.onmessage = ev => {
    let msg;
    try { msg = JSON.parse(ev.data); } catch (e) { return; }
    switch (msg.type) {
      case 'devices': loadDevices(); break;
      case 'service': loadSettings(); break;
      case 'files': loadSettings(); loadShares(); break;
      case 'shares': loadShares(); loadSettings(); break;
      case 'text': loadTexts(); break;
      case 'text-remove': loadTexts(); break;
      case 'transfer': loadStats(); loadSettings(); break;
      case 'settings': loadSettings(); break;
      case 'key': loadSettings(); refreshQR(); break;
      default: break;
    }
  };
  es.onerror = () => { /* 浏览器会自动重连 */ };
}

/* ---------------- 交互绑定 ---------------- */

function bind() {
  // 导航
  $$('[data-go]').forEach(el => el.addEventListener('click', () => go(el.dataset.go)));

  // 主题
  $('#themeBtn')?.addEventListener('click', () => {
    const order = ['system', 'light', 'dark'];
    const cur = localStorage.getItem(THEME_KEY) || 'system';
    setTheme(order[(order.indexOf(cur) + 1) % order.length]);
  });
  $$('[data-theme-set]').forEach(b => b.addEventListener('click', () => setTheme(b.dataset.themeSet)));

  // 语言
  $$('[data-lang-set]').forEach(b => b.addEventListener('click', () => setLang(b.dataset.langSet)));

  // 窗口
  $$('[data-win]').forEach(b => b.addEventListener('click', () => winCmd(b.dataset.win)));
  $('#titlebar')?.addEventListener('mousedown', e => {
    if (e.target.closest('button')) return;
    winCmd('drag');
  });

  // 刷新二维码 / 配对码
  $$('[data-refresh-pair]').forEach(b => b.addEventListener('click', async () => {
    try {
      const p = await api('/api/admin/pair', { method: 'POST' });
      S.pairLeft = p.left;
      setText('#pairCode', p.code);
      updatePairTtl();
      toast(t('配对码已刷新'));
    } catch (e) { toast(e.message); }
  }));

  $('#svcStop')?.addEventListener('click', () => setService(!S.cfg.online));
  $('#svcStart')?.addEventListener('click', () => setService(true));
  $('#svcToggle')?.addEventListener('click', () => setService(!S.cfg.online));

  $$('[data-refresh-addr]').forEach(b => b.addEventListener('click', () => syncAddr(true)));

  $$('[data-refresh-qr]').forEach(b => b.addEventListener('click', async () => {
    try {
      await api('/api/admin/key', { method: 'POST' });
      refreshQR();
      await loadPair();
      toast(t('二维码已刷新，旧链接失效'));
    } catch (e) { toast(e.message); }
  }));

  $('#copyAddr')?.addEventListener('click', async () => {
    const url = addrUrl();
    if (!url) { toast(t('还没有可用的访问地址')); return; }
    try {
      await navigator.clipboard.writeText(url);
      toast(t('地址已复制'));
    } catch (e) { toast(t('复制失败')); }
  });

  // 设备断开
  document.addEventListener('click', async e => {
    const kick = e.target.closest('[data-kick]');
    if (kick) {
      try { await api('/api/admin/devices/' + kick.dataset.kick, { method: 'DELETE' }); loadDevices(); toast(t('已断开')); }
      catch (err) { toast(err.message); }
    }
    const cancel = e.target.closest('[data-cancel]');
    if (cancel) {
      S.sends.delete(cancel.dataset.cancel);
      renderSends();
    }
    const copy = e.target.closest('[data-copy-text]');
    if (copy) {
      const m = S.texts.find(x => x.id === copy.dataset.copyText);
      if (m) { try { await navigator.clipboard.writeText(m.body); toast(t('已复制')); } catch (err) { toast(t('复制失败')); } }
    }
    const del = e.target.closest('[data-del-text]');
    if (del) {
      await api('/api/text/' + del.dataset.delText, { method: 'DELETE' });
      loadTexts();
    }
    const rev = e.target.closest('[data-reveal]');
    if (rev && rev.dataset.reveal) {
      api('/api/admin/reveal', { method: 'POST', body: JSON.stringify({ path: rev.dataset.reveal }) })
        .catch(err => toast(err.message));
    }
    const rp = e.target.closest('[data-reveal-path]');
    if (rp) {
      const p = revealPath(rp);
      if (!p) toast(t('这条记录没有对应的本机文件'));
      else api('/api/admin/reveal', { method: 'POST', body: JSON.stringify({ path: p }) })
        .catch(err => toast(err.message));
    }
    const un = e.target.closest('[data-unshare]');
    if (un) {
      await api('/api/admin/shares/' + un.dataset.unshare, { method: 'DELETE' });
      loadShares(); loadSettings(); toast(t('已移除'));
    }
  });

  // 发送文件
  const pick = $('#filePick');
  $$('[data-send]').forEach(b => b.addEventListener('click', () => pick.click()));
  pick?.addEventListener('change', async () => {
    const files = Array.from(pick.files || []);
    pick.value = '';
    if (files.length) await sendToOutbox(files);
  });

  // 文字发送
  $('#sendText')?.addEventListener('click', async () => {
    const box = $('#textSend');
    const body = box.value.trim();
    if (!body) return;
    try {
      await api('/api/text', { method: 'POST', body: JSON.stringify({ body }) });
      box.value = '';
      loadTexts();
    } catch (e) { toast(e.message); }
  });
  $('#textSend')?.addEventListener('keydown', e => {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) $('#sendText').click();
  });

  // 添加共享目录
  async function addShareDir() {
    try {
      const r = await api('/api/admin/browse', { method: 'POST' });
      if (!r.path) return;
      await api('/api/admin/shares', { method: 'POST', body: JSON.stringify({ path: r.path, writable: true }) });
      loadShares(); loadSettings();
      toast(t('已添加 {v}', { v: r.path }));
    } catch (e) {
      if (!/未选择/.test(e.message)) toast(e.message);
    }
  }
  $('#addShare')?.addEventListener('click', addShareDir);
  $('#shareEmptyAdd')?.addEventListener('click', addShareDir);

  $('#pickRecv')?.addEventListener('click', pickRecv);
  $('#pickRecv2')?.addEventListener('click', pickRecv);

  async function pickRecv() {
    try {
      const r = await api('/api/admin/browse', { method: 'POST' });
      if (!r.path) return;
      await save({ recvDir: r.path });
      toast(t('接收位置改为 {v}', { v: r.path }));
    } catch (e) {
      if (!/未选择/.test(e.message)) toast(e.message);
    }
  }

  // 暂存
  $('[data-open-storage]')?.addEventListener('click', async () => {
    try {
      const r = await api('/api/admin/browse', { method: 'POST' });
      if (!r.path) return;
      await save({ outboxDir: r.path });
      toast(t('发送暂存改为 {v}', { v: r.path }));
    } catch (e) {
      if (!/未选择/.test(e.message)) toast(e.message);
    }
  });

  $('#clearOutbox')?.addEventListener('click', async () => {
    try {
      await api('/api/admin/outbox/clear', { method: 'POST' });
      loadSettings(); toast(t('已清空发送暂存'));
    } catch (e) { toast(e.message); }
  });

  // 端口
  const port = $('#portInput');
  let appliedPort = S.cfg.port;
  const PORT_HINT = '端口范围 1024–65535，回车确认';
  function portFail(msg) {
    $('#portHint').textContent = t(msg);
    $('#portHint').style.color = 'var(--danger, #C0392B)';
    port.style.borderColor = 'var(--danger, #C0392B)';
  }
  function portOk() {
    $('#portHint').textContent = t(PORT_HINT);
    $('#portHint').style.color = '';
    port.style.borderColor = '';
  }
  port?.addEventListener('input', portOk);
  port?.addEventListener('keydown', async e => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    const n = parseInt(port.value, 10);
    if (!/^\d{1,5}$/.test(port.value) || n < 1024 || n > 65535) {
      portFail('端口需在 1024–65535 之间');
      return;
    }
    portOk();
    appliedPort = n;
    await save({ port: n });
    toast(t('端口改为 {n}，重启后生效', { n }));
    port.blur();
  });
  port?.addEventListener('blur', () => {
    if (port.value !== String(appliedPort)) port.value = appliedPort;
    portOk();
  });

  // 暂存路径
  const ob = $('#outboxInput');
  ob?.addEventListener('keydown', e => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    save({ outboxDir: ob.value.trim() });
    toast(t('暂存位置已更新'));
    ob.blur();
  });

  // 通用设置控件
  $$('[data-set]').forEach(el => {
    const key = el.dataset.set;
    if (el.type === 'checkbox') {
      el.addEventListener('change', () => save({ [key]: el.checked }));
    } else {
      el.addEventListener('change', () => {
        const v = el.tagName === 'SELECT' ? Number(el.value) : el.value;
        save({ [key]: Number.isNaN(v) ? el.value : v });
      });
    }
  });

  $('#kickAll')?.addEventListener('click', async () => {
    for (const d of S.devices) {
      await api('/api/admin/devices/' + d.id, { method: 'DELETE' }).catch(() => {});
    }
    loadDevices();
    toast(t('已断开全部会话'));
  });

  $$('[data-clear-notes]').forEach(b => b.addEventListener('click', async () => {
    for (const x of S.texts) {
      await api('/api/text/' + x.id, { method: 'DELETE' }).catch(() => {});
    }
    loadTexts();
    toast(t('已清空文字记录'));
  }));

  $('#clearHist')?.addEventListener('click', async () => {
    await api('/api/admin/history/clear', { method: 'POST' }).catch(() => {});
    loadStats();
    toast(t('已清除记录'));
  });

  $$('[data-filter]').forEach(b => b.addEventListener('click', () => {
    $$('[data-filter]').forEach(x => x.classList.toggle('is-on', x === b));
    S.filter = b.dataset.filter;
    renderHist();
  }));
}

async function save(patch) {
  try {
    S.cfg = await api('/api/admin/settings', { method: 'PUT', body: JSON.stringify(patch) });
    renderSettings();
  } catch (e) { toast(e.message); }
}

function winCmd(cmd) {
  try { window.ipc?.postMessage(JSON.stringify({ cmd })); } catch (e) { /* 浏览器预览无 IPC */ }
}

/* ---------------- 启动 ---------------- */

(async function boot() {
  applyTheme(localStorage.getItem(THEME_KEY) || 'system');
  applyLang(localStorage.getItem(LANG_KEY) || 'zh');
  try {
    const s = await api('/api/session');
    if (s.role !== 'admin') {
      location.href = '/p';
      return;
    }
  } catch (e) {
    toast(t('无法连接本地服务'));
    return;
  }
  bind();
  await loadAll();
  S.ready = true;
  renderSends();
  connectEvents();
  go(location.hash.slice(1) || 'connect');
  setInterval(() => {
    if (S.pairLeft > 0) S.pairLeft--;
    updatePairTtl();
    if (S.pairLeft <= 0 && !S.pairBusy) {
      S.pairBusy = true;
      loadPair().finally(() => { S.pairBusy = false; });
    }
  }, 1000);
  setInterval(sampleRate, 2000);
  setInterval(loadDevices, 20000);
  setInterval(() => syncAddr(false), 10000);
  window.addEventListener('focus', () => syncAddr(false));
  window.addEventListener('resize', drawChart);
  window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => {
    if ((localStorage.getItem(THEME_KEY) || 'system') === 'system') applyTheme('system');
  });
})();
