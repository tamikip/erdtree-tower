/* ============================================================
   应用主逻辑：外壳渲染 + 路由 + 启动页/Hub页 + 交互
   ============================================================ */

(function () {
  'use strict';

  var CFG = window.HOYO_CONFIG;
  var bridge = window.hoyoBridge;
  var UI = window.hoyoUI;
  var launchStates = {};
  var steamReminder = '游戏运行时要保持 Steam 登录。如果 Steam 弹出启动确认，切过去点一下。';

  /* 启动进度：顶部居中的横幅。挂在 #app 上而不是主页里，主页重画时不受影响，也不会被顶栏拖拽区挡住按钮。
     只建一次，之后只改变化的字和金线长度，进度才能平滑走。 */
  function launchBar() {
    var box = document.getElementById('launch-status');
    if (box) return box;
    box = el('section', 'launch-status',
      '<strong class="launch-title" aria-live="polite"></strong>' +
      '<div class="launch-line" role="progressbar" aria-label="当前启动阶段" aria-valuemin="0" aria-valuemax="100">' +
      '<i></i><img src="assets/icons/settings-star.svg" alt=""></div>' +
      '<div class="launch-meta"><span class="launch-detail"></span><span class="launch-count" translate="no"></span>' +
      '<span class="launch-time" translate="no"></span></div>' +
      '<div class="launch-note" role="note">' + esc(steamReminder) + '</div>' +
      '<div class="launch-acts"><button type="button" class="btn-ghost launch-log">打开日志</button>' +
      '<button type="button" class="launch-close" aria-label="收起" title="收起">' + CONTROL_SVG.close + '</button></div>');
    box.id = 'launch-status';
    box.hidden = true;
    box.querySelector('.launch-log').addEventListener('click', function () { bridge.settings.action('openLogs'); });
    box.querySelector('.launch-close').addEventListener('click', function () {
      var p = launchStates[state.game];
      if (p) p.dismissed = true;
      renderLaunchProgress();
    });
    document.getElementById('app').appendChild(box);
    return box;
  }

  /* 和上次写入的比，不和页面上的比：页面上的可能已经翻译过 */
  function launchText(node, text) {
    if (node.getAttribute('data-text') === text) return;
    node.setAttribute('data-text', text);
    node.textContent = text;
    node.hidden = !text;
  }

  /* 轻提示也在顶部居中，横幅在的时候往下让 */
  function placeToasts(box) {
    var root = document.documentElement;
    if (!box) { root.style.removeProperty('--toast-top'); return; }
    var app = document.getElementById('app').getBoundingClientRect();
    root.style.setProperty('--toast-top',
      Math.round(app.top + (box.offsetTop + box.offsetHeight) * app.width / 1280 + 8) + 'px');
  }

  function renderLaunchProgress() {
    var p = launchStates[state.game];
    var button = document.querySelector('.cta .btn-primary');
    if (button && button.getAttribute('data-action') === 'launch') button.disabled = !!(p && p.active);
    if (!p || p.phase === 'cancelled' || p.dismissed || state.route !== 'launcher') {
      var old = document.getElementById('launch-status');
      if (old && !old.hidden) leave(old, function () { old.hidden = true; placeToasts(null); });
      return;
    }
    var box = launchBar();
    var known = typeof p.percent === 'number' && isFinite(p.percent);
    var percent = known ? Math.max(0, Math.min(100, p.percent)) : 0;
    var seconds = Math.max(0, Math.floor(p.elapsed || 0));
    box.className = 'launch-status ' + (p.phase === 'failed' ? 'is-failed' : !p.active ? 'is-done' : known ? 'is-counting' : 'is-waiting');
    box.hidden = false;
    box.inert = false;
    launchText(box.querySelector('.launch-title'), p.text || '正在启动');
    launchText(box.querySelector('.launch-detail'), p.detail || '');
    launchText(box.querySelector('.launch-count'), known && p.active ? p.done + ' / ' + p.total : '');
    launchText(box.querySelector('.launch-time'), p.active ? Math.floor(seconds / 60) + ':' + ('0' + seconds % 60).slice(-2) : '');
    var line = box.querySelector('.launch-line');
    /* 换到下一阶段时进度从头开始，金线直接归位，不倒着退回去 */
    line.classList.toggle('jump', percent < Number(line.getAttribute('data-percent') || 0));
    line.setAttribute('data-percent', percent);
    line.style.setProperty('--p', percent + '%');
    if (known) line.setAttribute('aria-valuenow', Math.round(percent)); else line.removeAttribute('aria-valuenow');
    placeToasts(box);
  }

  /* 启动成功后宿主不再推送，横幅自己收起；失败的留着，等玩家看完点收起或重新启动 */
  var LAUNCH_STAY = { finished: 8000, running: 30000 };
  var launchTimer = null;
  function setLaunchProgress(p) {
    launchStates[p.game] = p;
    var isRunning = !!(p && (p.phase === 'running' || p.active));
    document.documentElement.toggleAttribute('data-game-running', isRunning);
    window.dispatchEvent(new Event('tower-game-state'));
    clearTimeout(launchTimer);
    if (LAUNCH_STAY[p.phase]) {
      launchTimer = setTimeout(function () { p.dismissed = true; renderLaunchProgress(); }, LAUNCH_STAY[p.phase]);
    }
    renderLaunchProgress();
  }

  var state = {
    route: 'launcher', // 'launcher' | 'hub'
    game: CFG.app.primaryGame || (CFG.hub.entries[0] && CFG.hub.entries[0].key),
    tab: 'notice',
    slide: 0,
    playing: true,
    hubIndex: 0, // Hub 页当前选中的卡片序号
    server: 0,   // 当前区服序号
    loaded: false, // Hub 首屏是否已过骨架屏
  };

  var carouselTimer = null;

  /* ================= 设置持久化 =================
     存 localStorage（宿主也可以接管：回 settings/loaded 覆盖）。
     这里只管"能本地生效"的那几项，业务性的交给宿主。
     ============================================== */
  var STORE_KEY = 'hoyo-launcher-settings';

  function loadStore() {
    try { return JSON.parse(localStorage.getItem(STORE_KEY) || '{}'); }
    catch (e) { return {}; }
  }

  function saveStore(patch) {
    var o = loadStore();
    Object.keys(patch).forEach(function (k) { o[k] = patch[k]; });
    try { localStorage.setItem(STORE_KEY, JSON.stringify(o)); } catch (e) { /* 忽略 */ }
    return o;
  }

  /* 影响下载行为的运行时参数。
     直接从持久化存储读，而不是从设置页的 setState ——
     否则某套 profile 没配「下载限速」这一行，限速就直接失效。 */
  var runtime = { limitSpeed: 0, maxTask: 3 };

  function loadRuntime() {
    var s = loadStore();
    runtime.limitSpeed = +s.limitSpeed || 0;
    runtime.maxTask = +s.maxTask || 3;
    return runtime;
  }

  /* 把设置里能本地生效的部分应用到界面 */
  function applyLocalSettings(vals) {
    var v = vals || loadStore();

    /* 语言：先把所有字典注册进去，再设当前语言。
       之前只在"设置里切语言"时注册，导致默认启动时 t() 全是裸 key。 */
    if (CFG.locales) {
      Object.keys(CFG.locales).forEach(function (k) {
        UI.setLocale(k, CFG.locales[k]);
      });
    }
    UI.setLocale('zh-CN', CFG.locales && CFG.locales['zh-CN']);
    window.launcherLanguage.apply(v.launcherLanguage, v.language);

    /* 动效：跟随系统偏好 */
    var sysReduced = window.matchMedia &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    UI.applyMotion(sysReduced);

    /* 字号缩放 */
    if (v.fontScale) {
      document.documentElement.style.setProperty(
        '--font-scale', (v.fontScale / 100).toFixed(2));
    }
  }

  /* 键盘可达 / 焦点圈：ui.js 已接管 html.kb 的切换 */
  function initA11y() {
    UI.initTooltips(document);
  }

  /* ================= 窗口尺寸自适应 =================
     设计画布固定 1280x720，随视口整体等比缩放并居中。
     WebView2 的 CSS 视口随系统 DPI 变化，不能假定与窗口像素相同。
     ================================================= */
  function fitCanvas() {
    var app = document.getElementById('app');
    if (!app) return;
    var stage = document.documentElement.classList.contains('stage');
    if (stage) { app.style.transform = ''; return; }
    var vw = window.innerWidth;
    var vh = window.innerHeight;
    var s = Math.min(vw / 1280, vh / 720);
    app.style.left = Math.max(0, (vw - 1280 * s) / 2) + 'px';
    app.style.top = Math.max(0, (vh - 720 * s) / 2) + 'px';
    app.style.transform = 'scale(' + s + ')';
  }

  /* ---------------- 工具 ---------------- */
  function el(tag, cls, html) {
    var n = document.createElement(tag);
    if (cls) n.className = cls;
    if (html != null) n.innerHTML = html;
    return n;
  }

  function esc(s) {
    return String(s == null ? '' : s).replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  }

  function gameOf(key) {
    return CFG.games[key] || null;
  }

  /* 文案：优先走 i18n 字典，没有再回退到传入的默认值 */
  function T(key, fb) {
    return UI ? UI.t(key, fb) : (fb != null ? fb : key);
  }

  function toast(msg, type, ms) {
    if (UI) UI.toast(msg, { type: type || 'info', duration: ms });
  }

  /* 当前游戏的主题色注入到根变量，切换游戏时整体变色 */
  function applyAccent(game) {
    /* 品牌色：主按钮底色 / 下划线 / 选中描边 / 悬停高亮都由 --brand 驱动。
       优先级：当前游戏页的 accent > config.app.accent（整套配置的默认色）> 默认主色。
       Hub 页没有"当前游戏"，就落到第二级，所以换主题只要在 app 里写一次。 */
    var A = (CFG && CFG.app) || {};
    var accent = (game && game.accent) || A.accent || '#ffdb29';
    var ink = (game && game.accentInk) || A.accentInk || '#16171a';
    var root = document.documentElement.style;
    root.setProperty('--brand', accent);
    root.setProperty('--brand-ink', ink);
    root.setProperty('--c-yellow-soft', accent);
  }

  /* ---------------- 外壳：窗口控制 ---------------- */
  var CONTROL_SVG = {
    settings: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" ' +
      'stroke-width="1.7" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/>' +
      '<path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33A1.65 1.65 0 0 0 14 20.83V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15 1.65 1.65 0 0 0 3.17 14H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68 1.65 1.65 0 0 0 10 3.17V3a2 2 0 0 1 4 0v.09A1.65 1.65 0 0 0 15 4.6a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.32 9 1.65 1.65 0 0 0 20.83 10H21a2 2 0 0 1 0 4h-.09A1.65 1.65 0 0 0 19.4 15Z"/></svg>',
    minimize: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" ' +
      'stroke-width="2" stroke-linecap="round"><path d="M4 12h16"/></svg>',
    maximize: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" ' +
      'stroke-width="2"><rect x="5" y="5" width="14" height="14" rx="1.5"/></svg>',
    close: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" ' +
      'stroke-width="2" stroke-linecap="round"><path d="M5 5l14 14M19 5L5 19"/></svg>',
  };

  function renderWindowControls() {
    var host = document.getElementById('winctl');
    host.innerHTML = '';
    CFG.windowControls.forEach(function (name) {
      var b = el('button', name === 'close' ? 'is-close' : '');
      b.setAttribute('data-action', name);
      b.title = { settings: '设置', minimize: '最小化', maximize: '最大化', close: '关闭' }[name] || name;
      b.setAttribute('aria-label', b.title);
      b.innerHTML = CONTROL_SVG[name];
      /* 齿轮：除了让 bridge 通知宿主，本地也把设置弹窗打开（假设宿主不接管） */
      if (name === 'settings') {
        b.addEventListener('click', function () {
          openSettings();
        });
      } else if (name === 'minimize' || name === 'maximize' || name === 'close') {
        /* 浏览器里没有宿主，点了要给出反馈，不能像坏了一样 */
        b.addEventListener('click', function () {
          if (!bridge.isWebView2) {
            toast(T('win.needHost', '窗口控制需要宿主 exe（浏览器里不可用）'), 'warn');
          }
        });
      }
      host.appendChild(b);
    });
  }

  /* ---------------- 左侧侧栏（官方 .hyp-side-bar）----------------
     顶部 logo（44x44 位于 (11.5,12)），底部游戏图标列表 + 分隔线 + 添加游戏按钮。
     官方几何：图标 36x36、间距 20、分隔线 margin-top 18、按钮 36x36。
  ------------------------------------------------ */
  function renderSidebar() {
    var S = CFG.sidebar || { games: [] };

    var lg = document.querySelector('#sidebarLogo img');
    if (lg && S.logo) lg.src = S.logo;

    var host = document.getElementById('sidebarBottom');
    host.innerHTML = '';

    /* 游戏图标列表 */
    var list = el('div', 'sidebar__games');
    (S.games || []).forEach(function (g) {
      var item = el('div', 'game-icon');
      item.setAttribute('data-side', g.key);
      item.setAttribute('data-tip', g.name || '');
      item.setAttribute('data-tip-place', 'right');
      /* 官方 .overlay 里放的是 .icon（20px 的下载箭头背景图）+ 进度环，
         默认【没有文字】。所以这里 progress 为空就不写文本，
         免得浮出一层金黄色字（实测官方该处是 (84,68,57) 而非黄色）。 */
      item.innerHTML =
        '<div class="game-icon__img"><img src="' + esc(g.icon) + '" alt="' + esc(g.name) + '">' +
        '<div class="game-icon__overlay' + (g.state === 'downloading' ? ' visible' : '') + '">'
        + (g.state === 'downloading' && g.progress ? esc(g.progress) : '') + '</div></div>' +
        '<div class="border"></div>' +
        (g.state === 'downloading'
          ? '<i class="game-icon__badge" title="有可用更新">' +
            '<svg viewBox="0 0 12 12"><path d="M6 1.5v6.5M3.2 5.4 6 8.2l2.8-2.8" ' +
            'fill="none" stroke="#16171a" stroke-width="1.7" ' +
            'stroke-linecap="round" stroke-linejoin="round"/></svg></i>'
          : '');
      item.addEventListener('click', function () {
        state.side = g.key;
        Array.prototype.forEach.call(list.children, function (c, k) {
          c.classList.toggle('on', (S.games[k] || {}).key === g.key);
        });
        var page = gameOf(g.key);
        if (page) {
          state.route = 'launcher';
          renderLauncher(g.key);
        } else {
          bridge.game.select(g.key);
        }
      });
      /* 右键：启动 / 定位 / 校验完整性 / 卸载 */
      item.addEventListener('contextmenu', function (e) {
        e.preventDefault();
        openGameMenu(item, g.key);
      });
      list.appendChild(item);
    });
    host.appendChild(list);


    /* 默认选中项 */
    var first = list.querySelector('.game-icon');
    if (first) first.classList.add('on');
  }

  /* ---------------- 右侧社交栏（官方 .hyp-game-social-media）----------------
     官方几何：容器 x=1228，每项 44x44，pitch 56，图标 36x36。
  ------------------------------------------------ */
  var SOCIAL_ICONS = {
    'social-wiki': '<path d="M12 5v16M12 5C9 3 5 3 2 4v15c3-1 7-1 10 2 3-3 7-3 10-2V4c-3-1-7-1-10 1Z"/>',
    'social-github': '<path fill="currentColor" stroke="none" d="M12 .3a12 12 0 0 0-3.79 23.39c.6.11.82-.26.82-.58v-2.24c-3.34.73-4.04-1.41-4.04-1.41-.55-1.39-1.34-1.76-1.34-1.76-1.09-.75.08-.73.08-.73 1.21.09 1.84 1.24 1.84 1.24 1.07 1.83 2.81 1.3 3.5.99.11-.78.42-1.3.76-1.6-2.67-.3-5.47-1.33-5.47-5.93 0-1.31.47-2.38 1.24-3.22-.12-.3-.54-1.52.12-3.18 0 0 1.01-.32 3.3 1.23a11.5 11.5 0 0 1 6 0c2.29-1.55 3.3-1.23 3.3-1.23.66 1.66.24 2.88.12 3.18.77.84 1.24 1.91 1.24 3.22 0 4.61-2.81 5.62-5.48 5.92.43.37.81 1.1.81 2.22v3.3c0 .32.22.7.83.58A12 12 0 0 0 12 .3Z"/>',
    'social-lobby': '<circle cx="9" cy="8" r="3"/><path d="M3 21v-3a6 6 0 0 1 12 0v3M16 5a3 3 0 0 1 0 6M21 21v-3a6 6 0 0 0-4-5.65"/>',
    'social-workshop': '<path d="M12 3 4 7.5v9L12 21l8-4.5v-9L12 3Z"/><path d="M12 12 4 7.5M12 12l8-4.5M12 12v9"/>',
    'social-expansion': '<path d="m12 2 10 5-10 5L2 7zM2 12l10 5 10-5M2 17l10 5 10-5"/>',
    'social-history': '<path d="M3 4v5h5M3 9a9 9 0 1 1 0 6"/><path d="M12 7v5l3 2"/>',
  };

  function renderSocial() {
    var host = document.getElementById('social');
    host.innerHTML = '';
    var prevGroup = null;
    (CFG.social || []).forEach(function (item) {
      if (prevGroup && item.group && item.group !== prevGroup) {
        var sep = el('div', 'social-sep');
        sep.setAttribute('aria-hidden', 'true');
        host.appendChild(sep);
      }
      prevGroup = item.group || prevGroup;
      var b = el('button', 'social-item' + (item.group ? ' is-' + item.group : ''));
      if (item.action === 'workshop') b.id = 'workshopTrigger';
      if (item.action === 'expansion') b.id = 'expansionTrigger';
      b.setAttribute('aria-label', item.label || '');
      b.innerHTML =
        (item.icon === 'social-qq' || item.icon === 'social-bilibili' || item.icon === 'social-afdian'
          ? '<span class="social-brand-icon ' + item.icon + '" aria-hidden="true"></span>'
          : SOCIAL_ICONS[item.icon]
          ? '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + SOCIAL_ICONS[item.icon] + '</svg>'
          : '<img src="assets/icons/' + esc(item.icon) + '.png" alt="">') +
        (item.badge ? '<i class="badge"></i>' : '') +
        '<span class="social-cap">' + esc(item.short || item.label || '') + '</span>';
      if (item.label && item.label !== item.short) b.title = item.label;
      b.addEventListener('click', function () {
        if (item.popup === 'account') { openAccountPopup(b); return; }
        /* href 用浏览器打开网页；action 交给宿主（打开日志目录、安装教程等本地功能） */
        if (item.href) {
          bridge.openExternal(item.href);
          toast(T('social.opening', '正在用浏览器打开') + '：' + (item.label || ''), 'info');
          return;
        }
        if (item.action) {
          if (item.action === 'lobby') { openLobby(); return; }
          if (item.action === 'workshop') { openWorkshop(); return; }
          if (item.action === 'openWiki') { openWikiOverlay(); return; }
          if (item.action === 'expansion') { showPacks(); bridge.expansion.list(); return; }
          if (item.action === 'troubleshoot') { openSettings('troubleshoot'); return; }
          bridge.settings.action(item.action);
          return;
        }
        if (item.panel) {
          /* 有内置面板的（更新日志/使用手册）走本地弹窗 */
          openModal(item.label || '提示', item.panel);
          return;
        }
        openModal(item.label || T('common.tip', '提示'),
          '<p>' + esc(T('social.todo', '这里可以接你自己的页面或宿主功能。')) + '</p>' +
          '<p>' + esc(T('social.hint', '在 config 里给这一项加 action 或 panel 字段即可生效。')) + '</p>');
      });
      host.appendChild(b);
    });
  }

  /* ---------------- 背景切换 ----------------
     dim = 背景之上的黑色遮罩不透明度（官方实测：Hub 0.221 / 启动页 0）
  ------------------------------------------------ */
  var bgShown = null;
  function applyBackground(game, dim, scrim, vignette) {
    var art = document.getElementById('bgArt');
    var title = document.getElementById('bgTitle');
    var bg = document.getElementById('bg');
    var sc = document.getElementById('bgScrim');
    var vg = document.getElementById('bgVignette');

    document.documentElement.style.setProperty(
      '--bg-dim', dim == null ? 0 : dim);
    if (sc) sc.classList.toggle('off', scrim === false);
    if (vg) {
      var v = vignette || (game && game.vignette) || '';
      if (v) {
        vg.src = v;
        vg.classList.remove('off');
      } else {
        vg.removeAttribute('src');
        vg.classList.add('off');
      }
    }

    /* 还是原来那张就不动，免得主页每次重画都闪一下 */
    var wanted = [game && game.background, game && game.titleOverlay, game && game.video].join('|');
    if (wanted === bgShown) return;
    bgShown = wanted;
    bg.classList.add('bg-fading');
    setTimeout(function () {
      art.src = (game && game.background) || '';
      /* 星光动画按背景换一套：星夜是金色光柱，黄金树是白天、只有飘落的金叶（astral-stars.js） */
      var scene = /tower-bg-(astral|erdtree)/.exec(art.src);
      var stars = document.getElementById('astralStars');
      stars.hidden = !scene;
      if (scene) {
        stars.setAttribute('data-scene', scene[1]);
        document.documentElement.setAttribute('data-scene', scene[1]);
      }
      /* 背景视频：官方 .hyp-background-player__video，有就盖在底图上 */
      setVideo(game && game.video);
      if (game && game.titleOverlay) {
        title.src = game.titleOverlay;
        title.style.display = '';
      } else {
        title.removeAttribute('src');
        title.style.display = 'none';
      }
      bg.classList.remove('bg-fading');
    }, 180);
  }

  /* 设置 → 常规里选的背景；没选过用默认那张 */
  function chosenBackground(game) {
    var name = loadStore().background;
    var bg = (game.backgrounds || []).filter(function (b) { return b.name === name; })[0];
    return bg ? { background: bg.art, titleOverlay: bg.titleOverlay || null } : game;
  }

  /* ---------------- 启动页 ---------------- */
  function renderLauncher(key) {
    var game = gameOf(key);
    if (!game) return renderHub();

    /* 宿主每次推状态都会重画这一页：轮播位置和选中的分页要留着 */
    state.game = key;

    applyAccent(game);
    applyBackground(chosenBackground(game), 0, game.scrim === true, game.vignette);
    bridge.game.select(key);

    var page = el('section', 'page page-launcher page-enter');

    /* --- 版本热点 chip ---
       官方 .hyp-info-button 里是【两张图叠着】（常态白底 / 悬停灰底），
       hover 时靠 :hover .hyp-image{translateY(-100%)} 整体上滚一格。
       所以这里必须渲染两张，只放一张的话悬停会把自己滚出去、底下空掉。 */
    /* 右侧立绘：放在页面最底层，按钮、资讯都压在它上面，不接收点击 */
    if (game.heroArt) {
      var hero = el('img', 'hero-art');
      hero.src = game.heroArt;
      hero.alt = '';
      hero.setAttribute('aria-hidden', 'true');
      var heroSlide = (game.carousel || [])[game.heroSlide || 0];
      if (heroSlide && heroSlide.detail) bindHero(hero, heroSlide);
      page.appendChild(hero);
    }

    var hotRow = el('div', 'hot-row');
    /* 没配 chip 就不显示（不再用占位图） */
    if (game.chip) {
      var chip = el('span', 'chip');
      var chipCfg = game.chip;
      var chipNormal = typeof chipCfg === 'string' ? chipCfg : chipCfg.normal;
      var chipHover = typeof chipCfg === 'string' ? null : chipCfg.hover;
      chipHover = chipHover || chipNormal;   /* 没配悬停态就复用常态，至少不会滑空 */
      chip.innerHTML =
        '<img src="' + esc(chipNormal) + '" alt="版本热点">' +
        '<img src="' + esc(chipHover) + '" alt="" aria-hidden="true">';
      chip.setAttribute('data-tip', '版本热点');
      chip.setAttribute('data-tip-place', 'top');
      chip.addEventListener('click', function () {
        var first = (game.carousel || [])[0];
        if (first && first.href) bridge.openExternal(first.href);
      });
      hotRow.appendChild(chip);
    }

    /* 播放/暂停按钮：官方仅在背景含视频时出现（.hyp-background-player__player） */
    if (game.pause) {
      var pause = el('button', 'pause-btn');
      pause.id = 'pauseBtn';
      pause.title = '暂停轮播';
      pause.innerHTML = '<svg viewBox="0 0 12 14"><rect x="0" y="0" width="4" height="14" rx="1"/>' +
        '<rect x="8" y="0" width="4" height="14" rx="1"/></svg>';
      pause.addEventListener('click', toggleCarousel);
      hotRow.appendChild(pause);
    }
    page.appendChild(hotRow);

    /* --- 操作面板：轮播 + 资讯列表共用一块面板（官方 .hyp-op-section，
           background: Mask-Secondary = rgba(0,0,0,.4)，border-radius:12px，
           实测 [128,380 384x290] = 轮播 178 + 资讯 112）--- */
    var panel = el('div', 'op-section');

    /* 活动轮播 */
    var slides = game.carousel || [];
    if (slides.length) {
      var car = el('div', 'carousel');
      var track = el('div', 'carousel-track');
      track.id = 'track';
      slides.forEach(function (s) {
        var sl = el('div', 'carousel-slide');
        sl.innerHTML = classBanner(s);
        sl.addEventListener('click', function () {
          if (s.detail) openClassDetail(s);
          else if (s.href) bridge.openExternal(s.href);
        });
        track.appendChild(sl);
      });
      car.appendChild(track);

      var dots = el('div', 'carousel-dots');
      dots.id = 'dots';
      slides.forEach(function (_, i) {
        var d = el('i', i === 0 ? 'on' : '');
        d.addEventListener('click', function (e) {
          e.stopPropagation();
          goSlide(i);
          startCarousel(slides.length);   /* 手动切换后重新计时 */
        });
        dots.appendChild(d);
      });
      car.appendChild(dots);

      /* 左右切换：鼠标移到轮播上才显示 */
      if (slides.length > 1) {
        [['prev', -1, 'M10 3 5 8l5 5'], ['next', 1, 'M6 3l5 5-5 5']].forEach(function (b) {
          var nav = el('button', 'carousel-nav ' + b[0]);
          nav.setAttribute('aria-label', b[1] < 0 ? '上一张' : '下一张');
          nav.innerHTML = '<svg viewBox="0 0 16 16"><path d="' + b[2] + '" fill="none" stroke="currentColor" ' +
            'stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>';
          nav.addEventListener('click', function (e) {
            e.stopPropagation();
            goSlide(state.slide + b[1]);
            startCarousel(slides.length);
          });
          car.appendChild(nav);
        });
      }
      /* 鼠标停在轮播上时不自动切换 */
      car.addEventListener('mouseenter', function () { state.carouselHover = true; });
      car.addEventListener('mouseleave', function () { state.carouselHover = false; });
      panel.appendChild(car);
    }

    /* 资讯面板（公告 / 指南） */
    var TABS = [
      ['notice', '公告'],
      ['info', '指南'],
    ];
    var notice = el('div', 'notice-list');

    var tabs = el('div', 'tabs');
    tabs.id = 'tabs';
    TABS.forEach(function (t) {
      var b = el('button', 'tab' + (t[0] === state.tab ? ' on' : ''), t[1]);
      b.setAttribute('data-tab', t[0]);
      b.addEventListener('click', function () {
        state.tab = t[0];
        Array.prototype.forEach.call(tabs.children, function (c) {
          c.classList.toggle('on', c.getAttribute('data-tab') === t[0]);
        });
        renderNews();
      });
      tabs.appendChild(b);
    });
    notice.appendChild(tabs);

    var news = el('ul', 'news');
    news.id = 'news';
    notice.appendChild(news);

    panel.appendChild(notice);
    page.appendChild(panel);

    /* --- 右下主按钮 ---
       三种态：
         未安装  disc = 下载箭头，品牌色底，文字「获取游戏」
         已安装  disc = 播放三角，品牌色底，文字「开始游戏」
         下载中  按钮切成 #0d0d0f 深底 + 白字，disc 换成 32px 圆环进度（圈内百分比） */
    var installed = !!game.installed;
    var cta = el('div', 'cta');
    var btn = el('button', 'btn-primary');
    btn.setAttribute('data-game', key);
    btn.setAttribute('data-action', installed ? 'launch' : 'download');
    btn.innerHTML =
      (installed
        ? '<span class="disc">' + CONTROL_PLAY_SVG + '</span>'
        : '<span class="disc"><i class="arrow"></i></span>') +
      '<span class="ring">' + ringSvg() + '</span>' +
      '<span class="label">' + esc(installed
        ? ((game.cta && game.cta.launchText) || '开始游戏')
        : ((game.cta && game.cta.text) || '获取游戏')) + '</span>';

    /* 主按钮的状态机：失败→重试 / 待安装→安装 / 下载中⇄暂停 / 未安装→开始下载。
       这些分支都要 stopPropagation，否则会被 bridge 的 data-action 兜底再发一次。 */
    btn.addEventListener('click', function (e) {
      var g = gameOf(key) || {};
      var t = tasks[key];
      if (t) {
        if (t.phase === 'failed') {
          e.stopPropagation(); e.preventDefault(); taskRetry(key); return;
        }
        if (t.phase === 'ready') {
          e.stopPropagation(); e.preventDefault(); taskInstallNow(key); return;
        }
        if (t.phase === 'downloading' || t.phase === 'paused') {
          e.stopPropagation(); e.preventDefault();
          if (t.paused) taskResume(key); else taskPause(key);
          return;
        }
        return;
      }
      if (!g.installed) {
        e.stopPropagation();
        e.preventDefault();
        taskStart(key, g.updateTo ? 'update' : 'install');
      }
    });

    cta.appendChild(btn);

    var sub = el('div', 'cta-sub', subRowFor(key));
    /* 已安装且有更新时，副行给一个次级入口「立即更新」 */
    sub.addEventListener('click', function (e) {
      if (e.target.closest('[data-act="lobby"]')) {
        e.preventDefault();
        e.stopPropagation();
        openLobby();
        return;
      }
      var a = e.target.closest('[data-act="update"]');
      if (!a) return;
      e.preventDefault();
      e.stopPropagation();
      taskStart(key, 'update');
    });
    cta.appendChild(sub);
    page.appendChild(cta);

    /* --- 下载任务列表（支持并发多任务，官方用 pending-box） ---
       容器常驻，内容由 taskRender 按 tasks 里的条目生成 */
    var tasksBox = el('div', 'tasks hide');
    tasksBox.id = 'tasks';
    page.appendChild(tasksBox);

    /* --- 底部进度 --- */
    if (game.progress) {
      page.appendChild(el('div', 'progress',
        esc(game.progress.text) + ' <b>' + esc(game.progress.done) + '/' + esc(game.progress.total) + '</b>'));
    }

    mount(page);
    renderLaunchProgress();
    /* 轮播要在挂载之后才启动：mount() 会先停掉旧的计时器（原外壳先启动再挂载，轮播从来不会自动切换）。
       宿主推送状态会重绘页面：轮播停在原来那张，不跳回第一张 */
    if (slides.length) {
      goSlide(state.slide);
      startCarousel(slides.length);
    }
    renderNews();
    /* 区服切换挂在 #view 里，必须等 mount 之后再插，否则会被 mount 清掉 */
    renderServerSwitcher(game);
    /* 挂载后再同步一次任务态：切页面/重进时正在下载的按钮要立刻显示进度 */
    taskRender();
  }

  /* 安装 / 更新状态变了：主页已经开着就只更新右下角，不整页重画（重画会让整个主页闪一下，还会打断轮播） */
  function syncLauncher(key) {
    if (state.route !== 'launcher' || state.game !== key) return;
    if (!document.querySelector('#view .btn-primary[data-game="' + key + '"]')) { renderLauncher(key); return; }
    taskRender();
    renderLaunchProgress();
  }

  /* 播放三角用 currentColor，颜色由 .btn-primary .disc 的 color 决定（= --brand）。
     写死 #fff 的话，换了浅色圆盘（--brand-ink）就会白底白三角看不见。 */
  var CONTROL_PLAY_SVG = '<svg viewBox="0 0 16 16" fill="currentColor">' +
    '<path d="M4 2.5l9 5.5-9 5.5z"/></svg>';

  function renderNews() {
    var host = document.getElementById('news');
    if (!host) return;
    var game = gameOf(state.game);
    if (game && game.announcement && state.tab === 'notice') {
      var release = game.announcement;
      var body = localizedRelease(release);
      var points = window.towerReleaseNotes.summary(body);
      if (!points.length) points = ['查看本次更新内容'];
      game.news.notice = points.map(function (point, i) {
        return { title: point, date: i ? '' : versionText(release.version), action: 'announcement' };
      });
    }
    var list = (game && game.news && game.news[state.tab]) || [];
    host.innerHTML = '';
    list.slice(0, 3).forEach(function (n, idx) {
      var li = el('li', 'news-item');
      li.style.animationDelay = (idx * 35) + 'ms';
      var title = window.towerReleaseNotes.title(n.title);
      li.innerHTML = '<span class="news-title">' + esc(title) + '</span>' +
        (n.date ? '<span class="news-date">' + esc(n.date) + '</span>' : '');
      li.addEventListener('click', function () {
        if (n.action === 'announcement') showAnnouncement(game.announcement);
        else if (n.action === 'openWiki') openWikiOverlay();
        else if (n.action === 'releaseHistory' || n.action === 'openGuide') bridge.settings.action(n.action);
        else if (n.action === 'troubleshoot') openSettings('troubleshoot');
        else if (n.action === 'expansions') { packDraft = null; openSettings('expansions'); bridge.expansion.list(); }
        else if (n.action === 'lobby') openLobby();
        else if (n.href && n.href !== '#') bridge.openExternal(n.href);
        else openModal(title, '<p>' + esc(title) + '</p>' +
          '<p style="color:rgba(255,255,255,.45)">这里可以放公告正文，或者改成用宿主打开真实网页。</p>');
      });
      host.appendChild(li);
    });
  }

  /* ---------------- 轮播控制 ---------------- */
  function goSlide(i) {
    var track = document.getElementById('track');
    var dots = document.getElementById('dots');
    if (!track) return;
    var total = track.children.length;
    state.slide = (i + total) % total;
    track.style.transform = 'translateX(' + -state.slide * 100 + '%)';
    if (dots) {
      Array.prototype.forEach.call(dots.children, function (d, k) {
        d.classList.toggle('on', k === state.slide);
      });
    }
  }

  function startCarousel(total) {
    stopCarousel();
    if (total <= 1) return;
    carouselTimer = setInterval(function () {
      if (state.playing && !state.carouselHover) goSlide(state.slide + 1);
    }, 5000);
  }

  function stopCarousel() {
    if (carouselTimer) {
      clearInterval(carouselTimer);
      carouselTimer = null;
    }
  }

  function toggleCarousel() {
    state.playing = !state.playing;
    var b = document.getElementById('pauseBtn');
    if (b) {
      b.title = state.playing ? '暂停轮播' : '继续轮播';
      b.innerHTML = state.playing
        ? '<svg viewBox="0 0 12 14"><rect x="0" y="0" width="4" height="14" rx="1"/>' +
          '<rect x="8" y="0" width="4" height="14" rx="1"/></svg>'
        : '<svg viewBox="0 0 12 14" fill="#fff"><path d="M1 0l11 7-11 7z"/></svg>';
    }
  }

  /* ---------------- Hub 游戏选择页 ----------------
     几何全部实测自官方：logo (110,28)-(268,112)，简介左边界 128 行距 22，
     卡片行左边界 128 底边 y=664，未选中 124x125 选中 139x137 间距 20，
     游戏名 ink 落在 y=675，预约角标 48x24 贴卡片左上角。
  ------------------------------------------------ */
  function renderHub() {
    state.route = 'hub';
    applyAccent(null);

    var H = CFG.hub;
    var cur = H.entries[state.hubIndex] || H.entries[0] || {};
    applyBackground(
      { background: cur.background || H.background, titleOverlay: null },
      cur.bgDim != null ? cur.bgDim : H.bgDim,
      cur.scrim != null ? cur.scrim : H.scrim
    );

    var page = el('section', 'page page-hub page-enter');

    /* 首次进 Hub 先出骨架屏（官方 .hyp-el-skeleton），图片就绪后再换真内容 */
    if (!state.loaded) {
      var logo0 = cur.landLogo || H.logo;
      if (logo0) {
        page.innerHTML = '<div class="hub-logo"><img src="' + esc(logo0) + '" alt=""></div>';
      }
      page.insertAdjacentHTML('beforeend', hubSkeletonHtml());
      mount(page);
      setTimeout(function () {
        state.loaded = true;
        if (state.route === 'hub') renderHub();
      }, 420);
      return;
    }

    /* 左上角落地 logo（条目可选覆盖，官方元素 210x160） */
    var logo = cur.landLogo || H.logo;
    if (logo) {
      var lg = el('div', 'hub-logo');
      lg.innerHTML = '<img id="hubLogo" src="' + esc(logo) + '" alt="">';
      page.appendChild(lg);
    }

    /* 游戏简介（条目可选覆盖） */
    var desc = cur.description || H.description;
    if (desc) {
      var dc = el('div', 'hub-desc');
      dc.id = 'hubDesc';
      dc.textContent = desc;
      page.appendChild(dc);
    }

    /* 卡片行 */
    var row = el('div', 'hub-row');
    row.id = 'hubRow';
    H.entries.forEach(function (e, i) {
      var item = el('div', 'hub-item' + (i === state.hubIndex ? ' on' : ''));
      item.setAttribute('data-hub', e.key);
      item.innerHTML =
        '<img class="card-img" src="' + esc(e.card) + '" alt="' + esc(e.name) + '">' +
        (e.reserve ? '<span class="hub-reserve">预约</span>' : '') +
        '<div class="hub-name">' + esc(e.name) + '</div>';

      item.addEventListener('click', function () {
        selectHubEntry(i, true);
      });
      row.appendChild(item);
    });
    page.appendChild(row);

    mount(page);
    var first = row.querySelector('.hub-item.on');
    if (first) bridge.game.select(first.getAttribute('data-hub'));
  }

  /* 选中 Hub 里的某个游戏；enterPage=true 时若该游戏有启动页就直接进去 */
  function selectHubEntry(i, enterPage) {
    var H = CFG.hub;
    var e = H.entries[i];
    if (!e) return;
    state.hubIndex = i;

    var row = document.getElementById('hubRow');
    if (row) {
      Array.prototype.forEach.call(row.children, function (c, k) {
        c.classList.toggle('on', k === i);
      });
    }

    var logo = e.landLogo || H.logo;
    var lg = document.getElementById('hubLogo');
    if (lg && logo) lg.src = logo;

    var dc = document.getElementById('hubDesc');
    if (dc) dc.textContent = e.description || H.description;

    bridge.game.select(e.key);

    if (enterPage && e.page && gameOf(e.page)) {
      state.route = 'launcher';
      renderLauncher(e.page);
    } else if (!enterPage) {
      applyBackground(
        { background: e.background || H.background, titleOverlay: null },
        e.bgDim != null ? e.bgDim : H.bgDim,
        e.scrim != null ? e.scrim : H.scrim
      );
    }
  }

  /* ---------------- 挂载与路由 ---------------- */
  function mount(node) {
    stopCarousel();
    var view = document.getElementById('view');
    view.innerHTML = '';
    view.appendChild(node);
  }

  function goHub() {
    renderHub();
  }

  /* ---------------- 弹窗 ---------------- */
  var packs = { active: '', ready: [], singles: ['erte', 'convergence', 'shs'], labels: {}, canCombineTools: false, canConvertTools: false, convertible: ['convergence', 'shs'], downloadable: [] };
  function getPackOrder() {
    var list = Array.isArray(packs.singles) && packs.singles.length ? packs.singles : ['erte', 'convergence', 'shs'];
    return list;
  }
  function packSingleName(key, en) {
    var custom = packs.labels && packs.labels[key];
    if (custom) return custom;
    var names = {erte:en ? 'Dark Souls III' : '黑暗之魂3', convergence:en ? 'Convergence' : '法魂', shs:en ? 'Shura' : '剑心修罗'};
    return names[key] || key.replace(/_/g, ' ').toUpperCase();
  }
  function packName(id, en) {
    if (!id) return en ? 'Base game' : '基础版';
    return id.split('-').map(function (key) { return packSingleName(key, en); }).join(' + ');
  }
  function canBuildCombo(id) {
    if (!id || id.indexOf('-') < 0) return false;
    if ((packs.buildable || []).indexOf(id) >= 0) return true;
    if (!packs.canCombineTools) return false;
    return id.split('-').every(function (part) { return (packs.ready || []).indexOf(part) >= 0; });
  }
  function isConvertibleSingle(key) {
    return !!packs.canConvertTools && (packs.convertible || ['convergence', 'shs']).indexOf(key) >= 0;
  }
  function isDownloadableSingle(key) {
    return Array.isArray(packs.downloadable) && packs.downloadable.indexOf(key) >= 0;
  }
  var packDraft = null;
  var packTimer = null;
  var PACK_STEP_PCT = { download: 10, extract: 75, restore_base: 88, copy: 12, params: 28, icons: 40, motions: 45, routing: 82, pools: 88, compile: 92, verify: 96 };
  var packVirtual = { startedAt: 0, step: '', basePct: 0, stepAt: 0, shownPct: 0 };
  function resetPackVirtual() {
    packVirtual = { startedAt: 0, step: '', basePct: 0, stepAt: 0, shownPct: 0 };
  }
  function packStepProfile(step, isCombo) {
    if (step === 'download') return null;
    if (step === 'icons') return isCombo ? { cap: 44, tau: 14 } : { cap: 86, tau: 45 };
    var profiles = {
      copy: { cap: 27, tau: 20 },
      params: { cap: 39, tau: 65 },
      motions: { cap: 81, tau: 22 },
      routing: { cap: 87, tau: 18 },
      extract: { cap: 87, tau: 28 },
      restore_base: { cap: 95, tau: 25 },
      pools: { cap: 95, tau: 35 },
      compile: { cap: 95, tau: 15 },
      verify: { cap: 99, tau: 12 }
    };
    return profiles[step] || null;
  }
  function realPackPct() {
    if (typeof packs.packProgress === 'number' && packs.packProgress >= 0) {
      return Math.min(100, Math.max(0, Math.round(packs.packProgress)));
    }
    return PACK_STEP_PCT[packs.packStep] || 10;
  }
  function computePackPct(realPct) {
    var now = Date.now();
    var startedAt = packs.packStartedAt || 0;
    var step = packs.packStep || '';
    if (packVirtual.startedAt !== startedAt) {
      packVirtual = { startedAt: startedAt, step: step, basePct: realPct, stepAt: now, shownPct: realPct };
    }
    var isCombo = String(packs.combining || '').indexOf('-') >= 0;
    var prof = packStepProfile(step, isCombo);
    if (!prof) {
      packVirtual.step = step;
      packVirtual.basePct = Math.max(packVirtual.shownPct, realPct);
      packVirtual.stepAt = now;
      packVirtual.shownPct = packVirtual.basePct;
      return Math.min(100, Math.max(0, Math.round(packVirtual.shownPct)));
    }
    if (step !== packVirtual.step || realPct > packVirtual.shownPct) {
      packVirtual.step = step;
      packVirtual.basePct = Math.max(packVirtual.shownPct, realPct);
      packVirtual.stepAt = now;
    }
    var next = Math.max(packVirtual.shownPct, realPct);
    if (prof.cap > packVirtual.basePct) {
      var elapsedSec = Math.max(0, (now - packVirtual.stepAt) / 1000);
      var curved = packVirtual.basePct + (prof.cap - packVirtual.basePct) * (1 - Math.exp(-elapsedSec / prof.tau));
      if (curved > next) next = curved;
    }
    packVirtual.shownPct = Math.min(99, next);
    return Math.min(99, Math.max(0, Math.round(packVirtual.shownPct)));
  }
  function formatPackElapsed(startedAt) {
    if (!startedAt || startedAt <= 0) return '';
    var sec = Math.max(0, Math.floor((Date.now() - startedAt) / 1000));
    var m = Math.floor(sec / 60), s = sec % 60;
    return (m < 10 ? '0' : '') + m + ':' + (s < 10 ? '0' : '') + s;
  }
  function stopPackTimer() {
    if (packTimer) { clearInterval(packTimer); packTimer = null; }
  }
  function ensurePackTimer() {
    if (packTimer) return;
    packTimer = setInterval(function () {
      var box = document.querySelector('#packList .pack-progress');
      if (!box || !packs.combining || !packs.packStartedAt) { stopPackTimer(); return; }
      var el = box.querySelector('.pack-elapsed');
      if (el) el.textContent = formatPackElapsed(packs.packStartedAt);
      var pct = computePackPct(realPackPct());
      var pctEl = box.querySelector('.pack-pct');
      var trackEl = box.querySelector('.pack-progress-track');
      var fillEl = box.querySelector('.pack-progress-fill');
      if (pctEl) pctEl.textContent = pct + '%';
      if (trackEl) trackEl.setAttribute('aria-valuenow', String(pct));
      if (fillEl) fillEl.style.width = pct + '%';
    }, 500);
  }
  function syncPackProgress(foot, busy, busyText, en) {
    if (!foot) return;
    var box = foot.querySelector('.pack-progress');
    if (!busy) {
      if (box) box.remove();
      resetPackVirtual();
      stopPackTimer();
      return;
    }
    var pct = computePackPct(realPackPct());
    var elapsed = formatPackElapsed(packs.packStartedAt);
    if (!box) {
      box = document.createElement('div');
      box.className = 'pack-progress';
      box.innerHTML = '<div class="pack-progress-head"><span class="pack-progress-label"></span><span class="pack-progress-meta"><span class="pack-pct"></span><span class="pack-elapsed"></span></span></div><div class="pack-progress-track" role="progressbar" aria-valuemin="0" aria-valuemax="100"><div class="pack-progress-fill"></div></div>';
      foot.appendChild(box);
    }
    var labelEl = box.querySelector('.pack-progress-label');
    var pctEl = box.querySelector('.pack-pct');
    var elapsedEl = box.querySelector('.pack-elapsed');
    var trackEl = box.querySelector('.pack-progress-track');
    var fillEl = box.querySelector('.pack-progress-fill');
    if (labelEl) labelEl.textContent = busyText;
    if (pctEl) pctEl.textContent = pct + '%';
    if (elapsedEl) elapsedEl.textContent = elapsed || '00:00';
    if (trackEl) trackEl.setAttribute('aria-valuenow', String(pct));
    if (fillEl) fillEl.style.width = pct + '%';
    if (packs.packStartedAt > 0) ensurePackTimer();
  }
  function renderPackList(container, draft) {
    if (!container) return;
    if (typeof draft === 'string') packDraft = draft;
    var lang = document.documentElement.lang || 'zh-CN';
    var en = lang === 'en-US', zhCN = lang === 'zh-CN', busy = !!packs.combining;
    var packOrder = getPackOrder();
    var selected = (busy ? packs.combining : typeof packDraft === 'string' ? packDraft : packs.active).split('-');
    var id = packOrder.filter(function (p) { return selected.indexOf(p) >= 0; }).join('-');
    var cached = !id || (packs.ready || []).indexOf(id) >= 0;
    var canBuild = canBuildCombo(id);
    var disabled = busy || id === packs.active || (!cached && !canBuild);
    var steps = en ? {download:'Downloading pack', extract:'Extracting archive', restore_base:'Restoring base assets', copy:'Preparing files', params:'Importing parameters', icons:'Building icon atlases', motions:'Merging animations & effects', pools:'Building enemies & shops', compile:'Compiling', verify:'Verifying files'} :
      {download:'下载拓展包', extract:'解压精简包', restore_base:'还原基础资源', copy:'准备文件', params:'导入装备与法术参数', icons:'生成图标图集', motions:'合并动作与特效', pools:'生成敌人与商店池', compile:'准备爬塔模块', verify:'核验奖励与存档配置'};
    steps.routing = en ? 'Checking weapon behaviors' : '核对武器攻击判定';
    var busyText = packs.packDetail || (steps[packs.packStep] || (en ? 'Working' : '处理中'));
    var hint = busy ? (busyText + (en ? ' · Keep this window open' : ' · 请保持启动器开启')) :
      !id ? (en ? 'Original launch settings' : '沿用基础版启动设置') :
      cached ? (en ? 'Ready · Separate save' : '已生成 · 独立存档') :
      canBuild ? (en ? 'First merge takes 1–2 minutes (reused next time).' : '首次勾选组合将自动零依赖合并，下次直接复用。') :
      (en ? 'Download or import the required single packs first.' : '请先下载或导入所需的单包拓展。');
    var sig = lang + ':' + (packs.canConvertTools ? 'c1:' : 'c0:') + (packs.downloadable || []).join('.') + ':' + packOrder.map(function (k) {
      return k + ':' + (((packs.ready || []).indexOf(k) >= 0) ? '1' : '0');
    }).join(',');
    var existing = container.querySelector('#packList');
    if (existing && existing.dataset.sig === sig) {
      var curStrong = existing.querySelector('.pack-current strong');
      if (curStrong) curStrong.textContent = packName(packs.active, en);
      existing.querySelectorAll('[data-pack]').forEach(function (card) {
        var key = card.dataset.pack;
        var checked = selected.indexOf(key) >= 0;
        var ready = (packs.ready || []).indexOf(key) >= 0;
        var isOff = !!(busy || (!ready && !checked));
        card.setAttribute('aria-pressed', String(checked));
        card.dataset.disabled = String(isOff);
        card.tabIndex = isOff ? -1 : 0;
        card.onclick = function (e) {
          if (isOff || e.target.closest('.pack-import, .pack-link')) return;
          renderPackList(container, packOrder.filter(function (k) { return (selected.indexOf(k) >= 0) !== (k === key); }).join('-'));
        };
      });
      existing.querySelectorAll('[data-pack-import]').forEach(function (btn) {
        var key = btn.dataset.packImport;
        btn.disabled = !!busy;
        btn.onclick = function (e) { e.stopPropagation(); bridge.expansion.convert(key); };
      });
      existing.querySelectorAll('[data-pack-download]').forEach(function (btn) {
        var key = btn.dataset.packDownload;
        btn.disabled = !!busy;
        btn.onclick = function (e) { e.stopPropagation(); bridge.expansion.download(key); };
      });
      var sumStrong = existing.querySelector('.pack-summary strong');
      var sumSmall = existing.querySelector('.pack-summary small');
      if (sumStrong) sumStrong.textContent = packName(id, en);
      if (sumSmall) sumSmall.textContent = hint;
      syncPackProgress(existing.querySelector('.pack-foot'), busy, busyText, en);
      var offBtn = existing.querySelector('#packOff');
      var applyBtn = existing.querySelector('#packApply');
      if (offBtn) {
        if (busy && packs.packCanCancel) {
          offBtn.disabled = false;
          offBtn.textContent = en ? 'Cancel download' : '取消下载';
          offBtn.onclick = function () { bridge.expansion.cancel(); };
        } else {
          offBtn.disabled = !!(busy || (!packs.active && !id));
          offBtn.textContent = en ? 'Disable all' : '关闭全部';
          offBtn.onclick = function () { packDraft = null; if (packs.active) bridge.expansion.select(''); else renderPackList(container, ''); };
        }
      }
      if (applyBtn) {
        applyBtn.disabled = !!disabled;
        applyBtn.textContent = busy ? (en ? 'Working…' : '处理中…') : !cached ? (en ? 'Build & apply' : '合并并启用') : (en ? 'Apply' : '应用选择');
        applyBtn.onclick = function () { packDraft = null; bridge.expansion.select(id); };
      }
      return;
    }
    container.innerHTML =
      '<div id="packList" data-sig="' + esc(sig) + '"><div class="pack-current">' + (en ? 'Active' : '当前启用') +
      '<strong>' + esc(packName(packs.active,en)) + '</strong><button class="btn-ghost" id="packsFolder">' + (en ? 'Folder' : '打开目录') + '</button></div><p>' +
      (en ? 'Check any combination of packs; each combo has its own save. Dark Souls III supports direct in-launcher download; Convergence / Shura support one-click Mod folder import.' :
       zhCN ? '可自由勾选任意组合，每种组合独立存档。黑暗之魂3 / 法魂支持启动器内直连一键下载安装，法魂 / 剑心修罗也支持选择原 Mod 目录一键导入（零环境依赖）。' :
       '可自由勾選任意組合，每種組合獨立存檔。黑暗之魂3 支援啟動器內直連一鍵下載安裝，法魂 / 劍心修羅支援選擇原 Mod 目錄一鍵匯入（零環境依賴）。') + '</p>' +
      packOrder.map(function (key) {
        var checked = selected.indexOf(key) >= 0, ready = (packs.ready || []).indexOf(key) >= 0;
        var isOff = !!(busy || (!ready && !checked));
        var label = packSingleName(key,en);
        var allowDirectDownload = isDownloadableSingle(key) && (key !== 'convergence' || zhCN);
        var actionBtns = [];
        if (allowDirectDownload) {
          actionBtns.push('<button type="button" class="pack-import" data-pack-download="' + key + '"' + (busy ? ' disabled' : '') + '>' +
            (ready ? (en ? 'Re-download' : '重新下载') : (en ? 'One-click Download' : '一键下载')) + '</button>');
        }
        if (isConvertibleSingle(key)) {
          actionBtns.push('<button type="button" class="pack-import" data-pack-import="' + key + '"' + (busy ? ' disabled' : '') + '>' +
            (ready ? (en ? 'Re-import' : '重新导入') : (en ? 'Import Mod' : '导入原 Mod')) + '</button>');
        }
        var actionBtn = actionBtns.join('');
        var sub = '';
        if (key === 'erte') {
          sub = '<span class="pack-sub">' +
            (en ? 'Slim pack (1.45 GB, direct CDN, resumable) · ' : '精简包（1.45 GB，免登录直连支持续传）· ') +
            '<a href="https://gitcode.com/tamikip/erdtree-tower/releases/erte-v146" class="pack-link" data-pack-url="https://gitcode.com/tamikip/erdtree-tower/releases/erte-v146">' +
            (en ? 'Manual page' : '手动页') + '</a></span>';
        } else if (key === 'convergence') {
          sub = '<span class="pack-sub">' +
            (en ? 'v3.0.4.1 (CN built-in) · ' :
             zhCN ? 'v3.0.4.1 精简包（1.75 GB，内置简中直连续传）· <a href="https://gitcode.com/tamikip/erdtree-tower/releases/convergence-v149" class="pack-link" data-pack-url="https://gitcode.com/tamikip/erdtree-tower/releases/convergence-v149">手动页</a> · ' :
             'v3.0.4.1 原版（內建簡中）· ') +
            '<a href="https://www.nexusmods.com/eldenring/mods/3419" class="pack-link" data-pack-url="https://www.nexusmods.com/eldenring/mods/3419">' +
            (en ? 'Nexus #3419' : '原版下载 (Nexus #3419)') + '</a></span>';
        } else if (key === 'shs') {
          sub = '<span class="pack-sub">' +
            (en ? 'v0.4.6 (SHS/ + dll/) · ' : 'v0.4.6（选 SHS 目录）· ') +
            '<a href="https://www.bilibili.com/video/BV1CxqBBzEGF/" class="pack-link" data-pack-url="https://www.bilibili.com/video/BV1CxqBBzEGF/">' +
            (en ? 'Author Page (Bilibili)' : '作者发布页 (B站)') + '</a></span>';
        }
        return '<div class="pack-option" data-pack="' + key + '" role="button" tabindex="' + (isOff ? '-1' : '0') +
          '" aria-pressed="' + checked + '" data-disabled="' + isOff + '">' +
          '<span class="pack-info"><strong class="pack-title">' + esc(label) + '</strong>' + sub + '</span>' +
          actionBtn +
          (!ready ? '<small>' + (en ? 'Not installed' : '未生成') + '</small>' : '<i aria-hidden="true"></i>') + '</div>';
      }).join('') +
      '<div class="pack-foot"><div class="pack-summary"><strong>' + esc(packName(id,en)) + '</strong><small>' + hint + '</small></div>' +
      '<div class="pack-actions"><button class="btn-ghost" id="packOff"' + ((busy && !packs.packCanCancel) || (!busy && !packs.active && !id) ? ' disabled' : '') + '>' +
      (busy && packs.packCanCancel ? (en ? 'Cancel download' : '取消下载') : (en ? 'Disable all' : '关闭全部')) + '</button><button class="btn-ghost primary" id="packApply"' +
      (disabled ? ' disabled' : '') + '>' + (busy ? (en ? 'Working…' : '处理中…') : !cached ?
      (en ? 'Build & apply' : '合并并启用') : (en ? 'Apply' : '应用选择')) + '</button></div></div></div>';
    container.querySelectorAll('#packList [data-pack]').forEach(function (card) {
      card.onclick = function (e) {
        if (card.dataset.disabled === 'true' || e.target.closest('.pack-import, .pack-link')) return;
        var key = card.dataset.pack;
        renderPackList(container, packOrder.filter(function (k) { return (selected.indexOf(k) >= 0) !== (k === key); }).join('-'));
      };
      card.onkeydown = function (e) {
        if ((e.key === 'Enter' || e.key === ' ') && e.target === card && card.dataset.disabled !== 'true') {
          e.preventDefault();
          var key = card.dataset.pack;
          renderPackList(container, packOrder.filter(function (k) { return (selected.indexOf(k) >= 0) !== (k === key); }).join('-'));
        }
      };
    });
    container.querySelectorAll('#packList [data-pack-import]').forEach(function (button) {
      button.onclick = function (e) { e.stopPropagation(); bridge.expansion.convert(button.dataset.packImport); };
    });
    container.querySelectorAll('#packList [data-pack-download]').forEach(function (button) {
      button.onclick = function (e) { e.stopPropagation(); bridge.expansion.download(button.dataset.packDownload); };
    });
    container.querySelectorAll('#packList [data-pack-url]').forEach(function (link) {
      link.onclick = function (e) {
        e.preventDefault();
        e.stopPropagation();
        if (bridge.openExternal) bridge.openExternal(link.dataset.packUrl);
      };
    });
    container.querySelector('#packsFolder').onclick = bridge.expansion.open;
    container.querySelector('#packApply').onclick = function () { packDraft = null; bridge.expansion.select(id); };
    container.querySelector('#packOff').onclick = function () {
      if (busy && packs.packCanCancel) { bridge.expansion.cancel(); return; }
      packDraft = null;
      if (packs.active) bridge.expansion.select(''); else renderPackList(container, '');
    };
    syncPackProgress(container.querySelector('#packList .pack-foot'), busy, busyText, en);
  }
  function showPacks(draft) {
    packDraft = typeof draft === 'string' ? draft : null;
    openSettings('expansions');
  }

  /* 退场：先播完淡出（样式 .leaving）再执行 done，不传 done 就移除节点。
     播放期间节点不再接收点击和键盘；系统设了「减少动态效果」就直接拿掉。
     以动画真正播完为准（机器卡时不会切掉半截），LEAVE_MAX 只在收不到结束事件时兜底。 */
  var LEAVE_MAX = 400;
  function leave(node, done) {
    if (!node || node.classList.contains('leaving')) return;
    done = done || function () { node.remove(); };
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) { done(); return; }
    node.classList.add('leaving');
    node.inert = true;
    var timer = setTimeout(finish, LEAVE_MAX);
    node.addEventListener('animationend', ended);
    function ended(e) {
      if (e.target === node && !e.pseudoElement && /Out$/.test(e.animationName)) finish();
    }
    function finish() {
      clearTimeout(timer);
      node.removeEventListener('animationend', ended);
      if (!node.classList.contains('leaving')) return;   /* 播到一半又被叫回来 */
      node.classList.remove('leaving');
      node.inert = false;
      done();
    }
  }
  function leaveDialog(dlg) {
    leave(dlg, function () { if (dlg.open) dlg.close(); });
  }
  /* 按 Esc 时浏览器会直接关掉 <dialog>，改成同样播完再关 */
  function softCancel(dlg) {
    dlg.addEventListener('cancel', function (e) {
      if (e.target !== dlg) return;
      e.preventDefault();
      leaveDialog(dlg);
    });
  }

  function openModal(title, bodyHtml) {
    dropModal();
    var mask = el('div', 'modal-mask');
    mask.id = 'modalMask';
    var m = el('div', 'modal');
    m.innerHTML =
      '<div class="modal-head"><span>' + esc(title) + '</span>' +
      '<button class="modal-close">' + CONTROL_SVG.close + '</button></div>' +
      '<div class="modal-body scroll">' + bodyHtml + '</div>';
    mask.appendChild(m);
    mask.addEventListener('click', function (e) {
      if (e.target === mask) closeModal();
    });
    m.querySelector('.modal-close').addEventListener('click', closeModal);
    document.getElementById('app').appendChild(mask);
  }

  document.addEventListener('click', function (e) {
    var b = e.target.closest('[data-copy]');
    if (!b) return;
    var text = b.getAttribute('data-copy');
    function failed() { toast('复制失败，请手动选中后复制', 'warn'); }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () { toast('已复制', 'success'); }, failed);
    } else failed();
  });

  var announced = new Set();
  function cleanReleaseTitle(raw) {
    return String(raw || '').replace(/\s*[（(]\s*[）)]\s*$/g, '').trim();
  }
  function versionText(label) {
    var text = cleanReleaseTitle(label);
    if (document.documentElement.lang !== 'en-US') return text;
    return text.replace('黄金树爬塔整合包','Erdtree Tower').replace('黄金树爬塔','Erdtree Tower')
      .replace('抢先测试版','Beta').replace('正式版','Stable').replace('启动器','Launcher')
      .replace('高 DPI 布局修复','High DPI fix').replace(/（/g,' (').replace(/）/g,')');
  }
  function localizedRelease(item) {
    var notes = window.towerReleaseNotes;
    var lang = document.documentElement.lang;
    var text = notes.select(item.notes, item.notesEn, lang);
    if (lang === 'en-US' && !item.notesEn && /[\u3400-\u9fff]/.test(text) && text === notes.select(item.notes, '', 'zh-CN')) {
      return window.towerEnglishReleases[item.tag] || text;
    }
    return text;
  }
  function releaseHtml(item) {
    var text = localizedRelease(item);
    var html = window.towerReleaseNotes.render(text);
    if (!html.trim()) return '<p>此版本未提供更新说明。</p>';
    if (document.documentElement.lang === 'en-US' && /[\u3400-\u9fff]/.test(text) && !item.notesEn &&
        text === window.towerReleaseNotes.select(item.notes, '', 'zh-CN')) {
      html = '<p>暂无英文说明，以下为发布原文。</p>' + html;
    }
    return html;
  }
  function showAnnouncement(item) {
    var game = gameOf(item.game);
    var update = game.installed && game.updateTo && game.updateTo === item.version;
    var previous = document.getElementById('updateAnnouncement');
    if (previous) previous.remove();
    var dlg = el('dialog', 'update-announcement');
    dlg.id = 'updateAnnouncement';
    dlg.setAttribute('aria-labelledby', 'announcementTitle');
    dlg.innerHTML = '<header><div><span>更新公告</span><h2 id="announcementTitle">' +
      (update ? '<span>发现新版本</span> · ' : '') + esc(versionText(item.version)) + '</h2></div>' +
      '<button class="modal-close" aria-label="关闭">' + CONTROL_SVG.close + '</button></header>' +
      '<div class="release-notes scroll" tabindex="0">' + releaseHtml(item) + '</div>' +
      '<footer>' + (update ? '<span>仅下载有变化的文件，更新前请先退出游戏。</span>' : '') +
      '<button class="btn-ghost later" autofocus>' + (update ? '等一下' : '关闭') + '</button>' +
      (update ? '<button class="btn-ghost primary now">立即更新</button>' : '') + '</footer>';
    dlg.addEventListener('close', function () { dlg.remove(); });
    softCancel(dlg);
    dlg.addEventListener('click', function (event) {
      var link = event.target.closest('a');
      if (link) {
        event.preventDefault();
        if (/^https?:\/\//i.test(link.href)) bridge.openExternal(link.href);
      } else if (event.target.closest('.now')) {
        leaveDialog(dlg);
        if (game.updateTo === item.version && game.announcement && game.announcement.tag === item.tag) {
          closeModal(); closeWorkshop(); taskStart(item.game, 'update');
        }
      } else if (event.target.closest('.later,.modal-close')) leaveDialog(dlg);
    });
    document.body.appendChild(dlg);
    dlg.showModal();
  }

  function showReleaseHistory(data) {
    var previous = document.getElementById('releaseHistory');
    if (!data.loading && !previous) return;
    var items = data.items || [];
    var prepared = items.map(function (item, index) {
      var published = item.date ? new Date(item.date) : null;
      var date = published && !isNaN(published.getTime()) ? published.toLocaleDateString(document.documentElement.lang) : '';
      var title = versionText(window.towerReleaseNotes.title(item.title));
      var notesHtml = releaseHtml(item);
      var rawSearch = (title + ' ' + date + ' ' + (item.tag || '') + ' ' + localizedRelease(item)).toLowerCase();
      return {
        item: item,
        index: index,
        date: date,
        title: title,
        notesHtml: notesHtml || '<p>此版本未提供面向玩家的更新说明。</p>',
        search: rawSearch,
      };
    });

    var shell =
      '<section id="releaseHistory" class="rh-shell">' +
        (data.loading && !prepared.length
          ? '<div class="rh-state"><div class="rh-spinner"></div><p role="status">' + esc(data.status || '正在读取更新历史…') + '</p></div>'
          : !prepared.length
          ? '<div class="rh-state"><p role="status">' + esc(data.status || '') + '</p><p>暂无可显示的更新记录。</p></div>'
          : '<div class="rh-split">' +
              '<aside class="rh-rail">' +
                '<div class="rh-search-wrap">' +
                  '<input class="rh-search" type="search" placeholder="搜索版本或更新内容…">' +
                '</div>' +
                '<div class="rh-list" role="tablist"></div>' +
              '</aside>' +
              '<article class="rh-reader"></article>' +
            '</div>') +
      '</section>';

    openModal('更新日志与历史', shell);
    var history = document.getElementById('releaseHistory');
    var modal = history.closest('.modal');
    modal.classList.add('release-history-modal');
    var head = modal.querySelector('.modal-head');
    if (head) {
      var titleSpan = head.querySelector('span');
      if (titleSpan) {
        titleSpan.innerHTML = '<span class="rh-head-cn">更新日志与历史</span>';
      }
    }

    if (prepared.length) {
      var listEl = history.querySelector('.rh-list');
      var readerEl = history.querySelector('.rh-reader');
      var searchEl = history.querySelector('.rh-search');
      var activeIdx = 0;

      function renderDetail(entry, animate) {
        if (!entry) {
          readerEl.innerHTML = '<div class="rh-empty">没有匹配的版本记录</div>';
          return;
        }
        var it = entry.item;
        var actionHtml = it.current
          ? '<span class="rh-pill rh-pill-current">当前安装版本</span>'
          : it.canRollback
          ? '<button class="btn-ghost rh-rollback" data-rollback="' + esc(it.tag) + '">回退到此版本</button>'
          : '';
        readerEl.innerHTML =
          '<div class="rh-detail' + (animate ? ' rh-detail-in' : '') + '">' +
            '<div class="rh-detail-head">' +
              '<div class="rh-detail-titles">' +
                '<h3>' + esc(entry.title) + '</h3>' +
                '<div class="rh-detail-meta">' +
                  (entry.date ? '<time>' + esc(entry.date) + '</time>' : '') +
                  (entry.index === 0 ? '<span class="rh-pill rh-pill-latest">最新记录</span>' : '') +
                '</div>' +
              '</div>' +
              '<div class="rh-detail-act">' + actionHtml + '</div>' +
            '</div>' +
            '<div class="release-notes">' + entry.notesHtml + '</div>' +
          '</div>';
        readerEl.scrollTop = 0;
      }

      function renderList(filter) {
        var q = String(filter || '').trim().toLowerCase();
        var filtered = q ? prepared.filter(function (e) { return e.search.indexOf(q) !== -1; }) : prepared;
        listEl.innerHTML = '';
        if (!filtered.length) {
          listEl.innerHTML = '<div class="rh-list-empty">无匹配结果</div>';
          renderDetail(null, false);
          return;
        }
        if (!filtered.some(function (e) { return e.index === activeIdx; })) {
          activeIdx = filtered[0].index;
        }
        filtered.forEach(function (entry) {
          var btn = el('button', 'rh-item' + (entry.index === activeIdx ? ' on' : ''));
          btn.setAttribute('role', 'tab');
          btn.setAttribute('aria-selected', entry.index === activeIdx ? 'true' : 'false');
          var tags = '';
          if (entry.index === 0) tags += '<span class="rh-tag rh-tag-latest">最新</span>';
          if (entry.item.current) tags += '<span class="rh-tag rh-tag-current">当前</span>';
          btn.innerHTML =
            '<div class="rh-item-top">' +
              '<span class="rh-item-title">' + esc(entry.title) + '</span>' +
            '</div>' +
            '<div class="rh-item-sub">' +
              (entry.date ? '<time>' + esc(entry.date) + '</time>' : '<span></span>') +
              (tags ? '<span class="rh-item-tags">' + tags + '</span>' : '') +
            '</div>';
          btn.addEventListener('click', function () {
            if (activeIdx === entry.index) return;
            activeIdx = entry.index;
            listEl.querySelectorAll('.rh-item').forEach(function (n) {
              var on = n === btn;
              n.classList.toggle('on', on);
              n.setAttribute('aria-selected', on ? 'true' : 'false');
            });
            renderDetail(entry, true);
          });
          listEl.appendChild(btn);
        });
        var curEntry = filtered.filter(function (e) { return e.index === activeIdx; })[0] || filtered[0];
        renderDetail(curEntry, false);
      }

      searchEl.addEventListener('input', function () { renderList(searchEl.value); });
      renderList('');
    }

    history.addEventListener('click', function (event) {
      var rollback = event.target.closest('[data-rollback]');
      if (rollback) {
        event.preventDefault();
        bridge.settings.action('switchVersion', { tag: rollback.getAttribute('data-rollback') });
        closeModal();
        return;
      }
      var link = event.target.closest('.release-notes a');
      if (!link) return;
      event.preventDefault();
      if (/^https?:\/\//i.test(link.href)) bridge.openExternal(link.href);
    });
  }

  /* 立绘点击：只认人物身上不透明的像素（图片四周的透明区域不算），点了弹出对应职业介绍 */
  function bindHero(hero, slide) {
    var canvas = null;
    function solid(e) {
      if (!hero.naturalWidth) return false;
      if (!canvas) {
        canvas = document.createElement('canvas');
        canvas.width = hero.naturalWidth;
        canvas.height = hero.naturalHeight;
        canvas.getContext('2d').drawImage(hero, 0, 0);
      }
      var r = hero.getBoundingClientRect();
      var x = Math.floor((e.clientX - r.left) / r.width * canvas.width);
      var y = Math.floor((e.clientY - r.top) / r.height * canvas.height);
      if (x < 0 || y < 0 || x >= canvas.width || y >= canvas.height) return false;
      try { return canvas.getContext('2d').getImageData(x, y, 1, 1).data[3] > 60; }
      catch (err) { return true; }   /* 读不了像素时退回整张图可点 */
    }
    hero.addEventListener('mousemove', function (e) { hero.classList.toggle('hot', solid(e)); });
    hero.addEventListener('mouseleave', function () { hero.classList.remove('hot'); });
    hero.addEventListener('click', function (e) {
      if (solid(e)) { e.stopPropagation(); openClassDetail(slide); }
    });
  }

  /* 轮播图的职业介绍：插画、定位、专属机制、起手装备与擅长的武器，不再放跳去项目主页的链接 */
  function classBanner(slide, cssClass) {
    var image = '<img src="' + esc(slide.img) + '" alt="">';
    if (!slide.detail) return image;
    var art = slide.img.replace(/\.webp$/, '-art.webp');
    return '<div class="class-art ' + (cssClass || '') + '"><div class="banner-original">' + image + '</div>' +
      '<div class="banner-localized"><img src="' + esc(art) + '" alt=""><div class="banner-copy"><strong>' +
      esc(slide.detail.name) + '</strong><span>' + esc(slide.detail.role) + '</span><small>' + esc(slide.detail.mechanic[0]) + '</small></div></div></div>';
  }

  function openClassDetail(slide) {
    var d = slide.detail;
    var row = function (label, value) {
      return '<div class="class-row"><span class="k">' + esc(label) + '</span><span class="v">' + esc(value) + '</span></div>';
    };
    openModal(d.name,
      '<div class="class-detail" style="--class-accent:' + esc(d.accent || '') + '">' +
      classBanner(slide, 'class-banner') +
      row('定位', d.role) +
      '<div class="class-row mech"><span class="k">专属机制</span><span class="v"><b>' + esc(d.mechanic[0]) + '</b>　' +
        esc(d.mechanic[1]) + '</span></div>' +
      row('起手装备', d.kit) +
      row('擅长', d.bias) +
      '<p class="class-note">奖励里的武器约七成来自擅长的类型。</p>' +
      '</div>');
  }

  function closeModal() {
    var old = document.getElementById('modalMask');
    if (!old || old.classList.contains('leaving')) return;
    if (old.querySelector('#lobbyDialog')) bridge.lobby.close();
    leave(old);
  }
  /* 要开新弹窗时，旧的（包括正在退场的）立刻让位，页面上不会有两个同名弹窗 */
  function dropModal() {
    var old = document.getElementById('modalMask');
    if (!old) return;
    if (!old.classList.contains('leaving') && old.querySelector('#lobbyDialog')) bridge.lobby.close();
    old.remove();
  }

  /* ================= 全屏页外壳 =================
     设置、联机大厅、创意工坊共用（样式 .sky-page）：星夜原画打底，
     左栏金树徽记 + 页签 + 金枝，右侧标题 + 金线 + 内容。 */
  var SKY_CREST = '<img class="set-crest" src="assets/icons/settings-erdtree.svg" alt="">';
  var SKY_BRANCH = '<img class="er-menu-foot" src="assets/icons/settings-branch.svg" alt="">';

  /* tabs：[值, 名称, lobbyIcon 图标名]；attr 是点击处理用的属性，如 data-lobby */
  function skyMenu(attr, tabs) {
    return '<div class="set-menu">' + SKY_CREST +
      '<div class="er-menu-list"><div class="er-tab-indicator no-anim" aria-hidden="true"></div>' +
      tabs.map(function (t) {
        return '<button class="set-tab" ' + attr + '="' + t[0] + '" data-tab-key="' + t[0] + '"><span class="er-tab-icon">' + lobbyIcon(t[2]) +
          '</span><span class="er-tab-text">' + t[1] + '</span></button>';
      }).join('') + '</div>' + SKY_BRANCH + '</div>';
  }

  function skyHeader(title, note, id) {
    return '<div class="card-header"><span class="er-title-cn"' + (id ? ' id="' + id + '"' : '') + '>' + esc(title || '') + '</span>' +
      (note ? '<span class="er-title-note">' + esc(note) + '</span>' : '') +
      '<div class="er-title-rule"><span class="er-rule-line"></span><img class="er-rule-star" src="assets/icons/settings-star.svg" alt="">' +
      '<span class="er-rule-line"></span></div></div>';
  }

  /* 切到某个页签：高亮、星芒位置；换页时标题和内容重新滑入 */
  function skySelect(dlg, key) {
    var changed = dlg.getAttribute('data-tab') !== key, first = !dlg.hasAttribute('data-tab');
    dlg.setAttribute('data-tab', key);
    dlg.querySelectorAll('.set-tab').forEach(function (tab) {
      var on = tab.getAttribute('data-tab-key') === key;
      tab.classList.toggle('on', on);
      if (on) tab.setAttribute('aria-current', 'true'); else tab.removeAttribute('aria-current');
    });
    syncSettingsTabIndicator(dlg.querySelector('.er-menu-list'), first || !changed);
    if (changed && !first) {
      var content = dlg.querySelector('.set-content');
      content.classList.remove('er-panel-enter');
      void content.offsetWidth;
      content.classList.add('er-panel-enter');
    }
  }

  /* ================= 创意工坊 =================
     自动从 GitHub 拉取带有专属标识 topic:erdtree-tower-mod 的扩展仓库，
     读取 erdtree-tower-mod.json 清单并支持一键安装/更新/卸载到 plugins/。 */
  var workshopState = { loading: false, error: '', mods: [], query: '', busyRepo: '', topic: 'erdtree-tower-mod' };

  function openWorkshop() {
    var old = document.querySelector('.ws-mask');
    if (old && !old.classList.contains('leaving')) return;
    if (old) old.remove();
    workshopState = { loading: true, error: '', mods: [], query: '', scope: 'all', busyRepo: '', topic: 'erdtree-tower-mod' };
    dropModal();
    var mask = el('div', 'modal-mask ws-mask');
    var dlg = el('section', 'set-dialog sky-page');
    dlg.id = 'workshopDialog';
    dlg.tabIndex = -1;
    dlg.setAttribute('role', 'dialog');
    dlg.setAttribute('aria-modal', 'true');
    dlg.setAttribute('aria-labelledby', 'wsTitle');
    dlg.innerHTML = '<button class="set-close" data-ws="close" aria-label="关闭">' + CONTROL_SVG.close + '</button>' +
      skyMenu('data-ws="filter" data-scope', [['all', '全部扩展', 'grid'], ['gameplay', '玩法扩展', 'sword'], ['client', '纯客户端', 'screen']]) +
      '<div class="set-content">' + skyHeader('创意工坊', '', 'wsTitle') + '<div class="sky-body">' +
      '<div class="sky-tools"><label class="sky-search">' + lobbyIcon('search') +
      '<input class="inp" id="wsSearch" aria-label="搜索扩展" placeholder="搜索名称、作者或简介…"></label>' +
      '<button class="btn-ghost" data-ws="plugins">本地插件</button>' +
      '<button class="btn-ghost sky-square" data-ws="refresh" title="刷新工坊" aria-label="刷新工坊">' + lobbyIcon('refresh') + '</button></div>' +
      '<div class="ws-results"></div></div></div><dialog class="ws-detail" aria-labelledby="wsDetailTitle"></dialog>';
    mask.appendChild(dlg);
    document.getElementById('app').appendChild(mask);
    applySettingsBackdrop();
    softCancel(dlg.querySelector('.ws-detail'));
    dlg.focus();
    dlg.querySelector('#wsSearch').addEventListener('input', function () {
      workshopState.query = this.value;
      dlg.querySelector('.ws-results').scrollTop = 0;
      renderWorkshop();
    });
    renderWorkshop();
    bridge.workshop.list('');
  }

  function closeWorkshop() {
    var mask = document.querySelector('.ws-mask');
    if (!mask || mask.classList.contains('leaving')) return;
    leave(mask);
    var trigger = document.getElementById('workshopTrigger');
    if (trigger) trigger.focus();
  }

  function renderWorkshop() {
    var dlg = document.getElementById('workshopDialog');
    if (!dlg) return;
    var W = workshopState;
    dlg.querySelector('[data-ws="refresh"]').disabled = W.loading;
    var q = (W.query || '').trim().toLowerCase();
    var shown = W.mods.filter(function (m) {
      return (W.scope === 'all' || W.scope === (m.scope === 'client' ? 'client' : 'gameplay')) &&
        [m.name, m.repo, m.author, m.description].join(' ').toLowerCase().indexOf(q) >= 0;
    });
    skySelect(dlg, W.scope);
    var html = W.error ? '<p class="ws-error" role="alert">' + esc(W.error) + '</p>' : '';
    if (!shown.length && !W.error) {
      html += '<p class="ws-empty">' + (W.loading ? '正在加载扩展…' : W.mods.length ? '没有匹配的扩展' : '暂无公开扩展') + '</p>';
    }
    shown.forEach(function (m, index) {
        var busy = W.busyRepo && W.busyRepo.toLowerCase() === (m.repo || '').toLowerCase();
        var scopeTag = m.scope === 'client' ? '纯客户端' : '玩法扩展';
        var ver = m.version ? 'v' + m.version : '未发布版本';
        var canDownload = !!m.downloadUrl;
        var actionBtn = '';
        if (busy) {
          actionBtn = '<button class="btn-ghost" disabled>安装中…</button>';
        } else if (m.installed && m.updateAvailable && canDownload) {
          actionBtn = '<button class="btn-ghost" data-ws="uninstall" data-repo="' + esc(m.repo) + '">卸载</button>' +
            '<button class="btn-ghost primary" data-ws="install" data-repo="' + esc(m.repo) + '">更新至 ' + esc(ver) + '</button>';
        } else if (m.installed) {
          actionBtn = '<span class="ws-installed">已安装</span>' +
            '<button class="btn-ghost" data-ws="uninstall" data-repo="' + esc(m.repo) + '">卸载</button>';
        } else if (canDownload) {
          actionBtn = '<button class="btn-ghost primary" data-ws="install" data-repo="' + esc(m.repo) + '">安装</button>';
        } else {
          actionBtn = '<button class="btn-ghost" disabled title="该仓库尚未发布包含 .dll 或 .zip 的 Release">暂无发布包</button>';
        }
        html += '<article class="ws-card" style="--i:' + Math.min(index, 12) + '"><div class="ws-cover">' + lobbyIcon('package') +
          (m.iconUrl ? '<img alt="" src="' + esc(m.iconUrl) + '">' : '') + '</div>' +
          '<div class="ws-copy"><div class="ws-head"><button class="ws-name" data-ws="details">' + esc(m.name || m.repo) + '</button>' +
          '<span class="ws-scope" title="' + (m.scope === 'client' ? '只在本机生效' : '联机时全队需使用相同版本') + '">' + scopeTag + '</span></div>' +
          '<small>' + [m.author, ver, m.stars ? '★ ' + m.stars : ''].filter(Boolean).map(esc).join(' · ') + '</small>' +
          '<p>' + esc(m.description || '') + '</p></div>' +
          '<div class="ws-actions"><div class="ws-buttons">' + actionBtn + '</div>' +
          '<div class="ws-links"><button class="ws-link" data-ws="details">详情</button>' +
          (m.htmlUrl ? '<button class="ws-link" data-ws="open" data-url="' + esc(m.htmlUrl) + '">主页 ↗</button>' : '') +
          '</div></div></article>';
    });
    /* 只在列表刚加载出来时逐行滑入；搜索、换分类、安装状态变化的重画不重播 */
    var results = dlg.querySelector('.ws-results');
    results.classList.toggle('fresh', !!W.fresh);
    W.fresh = false;
    results.innerHTML = html;
    dlg.querySelectorAll('.ws-cover img').forEach(function (img) {
      img.onerror = function () { img.remove(); };
      if (img.complete && !img.naturalWidth) img.remove();
    });
  }

  document.addEventListener('click', function (e) {
    var btn = e.target.closest('[data-ws]');
    if (!btn) return;
    var act = btn.getAttribute('data-ws');
    if (act === 'close') { closeWorkshop(); return; }
    if (act === 'details') {
      var card = btn.closest('.ws-card');
      var detail = document.querySelector('#workshopDialog .ws-detail');
      detail.innerHTML = '<button class="btn-ghost" data-ws="dismiss">关闭</button><h3 id="wsDetailTitle"></h3><small></small><p></p>';
      detail.querySelector('h3').textContent = card.querySelector('.ws-name').textContent;
      detail.querySelector('small').textContent = card.querySelector('small').textContent + ' · ' + card.querySelector('.ws-scope').title;
      detail.querySelector('p').textContent = card.querySelector('p').textContent;
      detail.showModal();
      detail.scrollTop = 0;
      return;
    }
    if (act === 'dismiss') { leaveDialog(btn.closest('dialog')); return; }
    if (act === 'filter') { workshopState.scope = btn.dataset.scope; document.querySelector('#workshopDialog .ws-results').scrollTop = 0; renderWorkshop(); return; }
    if (act === 'refresh') { workshopState.loading = true; workshopState.error = ''; renderWorkshop(); bridge.workshop.list(workshopState.query || ''); return; }
    if (act === 'plugins') { openSettings('plugins'); return; }
    if (act === 'install') { bridge.workshop.install(btn.getAttribute('data-repo')); return; }
    if (act === 'uninstall') { bridge.workshop.uninstall(btn.getAttribute('data-repo')); return; }
    if (act === 'open') { bridge.workshop.open(btn.getAttribute('data-url')); return; }
  });

  /* ================= 联机大厅 =================
     房间列表由宿主用 Steam 大厅查询（TowerHost.LobbyListAsync），开房 / 加入时必须确认拓展包同步后再写入无缝联机密码并启动游戏。
     lobbyState.view：'list' 房间列表 | 'host' 开房表单 | 'code' 输入房间码 */
  var lobbyState = {
    view: 'list', loading: false, error: '', rooms: [], version: '', activePack: '',
    joining: null, mine: null, query: '', hostConfirmed: false,
    confirmRoom: null, confirmChecked: false, confirmPass: '',
  };
  var LOBBY_ICONS = {
    package: SOCIAL_ICONS['social-workshop'],
    grid: '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>',
    sword: '<path d="m7 15 11-11 3-1-1 4L9 18M5 13l6 6M8 16l-5 5"/>',
    screen: '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="M12 17v4m-5 0h10"/>',
    party: '<circle cx="9" cy="8" r="3"/><path d="M3 21v-3a6 6 0 0 1 12 0v3M16 5a3 3 0 0 1 0 6M21 21v-3a6 6 0 0 0-4-5.65"/>',
    bolt: '<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    key: '<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9M16 7l3 3"/>',
    search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
    refresh: '<path d="M20 12a8 8 0 1 1-2.34-5.66M20 4v5h-5"/>',
    copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V6a2 2 0 0 1 2-2h9"/>',
    lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    back: '<path d="m15 18-6-6 6-6"/>',
    close: '<path d="M6 6l12 12M18 6 6 18"/>',
    alert: '<circle cx="12" cy="12" r="9"/><path d="M12 8v5M12 16.5v.5"/>',
  };
  function lobbyIcon(name) {
    return '<svg class="lb-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + LOBBY_ICONS[name] + '</svg>';
  }
  function lobbyActivePack() {
    return typeof lobbyState.activePack === 'string' && lobbyState.activePack !== '' ? lobbyState.activePack : (packs.active || '');
  }
  function lobbyRoomPackLabel(r, en) {
    if (!r) return packName('', en);
    if (r.syncState === 'unknown') {
      return (en ? 'Unknown pack' : '未知拓展包') + (r.roomPackCode ? ' (' + r.roomPackCode + ')' : '');
    }
    return packName(r.roomPack || '', en);
  }
  function lobbyStatus(r) {
    if (r.full) return { text: '已满', cls: 'full', blocked: true, inspectable: false };
    if (r.started) return { text: '旅程中', cls: 'run', blocked: true, inspectable: false };
    if (!r.open) return { text: '等待房主开放', cls: 'wait', blocked: true, inspectable: false };
    if (r.roomError) return { text: '不可加入', cls: 'full', blocked: true, inspectable: false };
    var sync = r.syncState || (r.sameVersion ? 'synced' : 'mismatch');
    if (sync === 'synced') {
      return r.locked ? { text: '需要口令', cls: 'lock', blocked: false, inspectable: false } : { text: '可加入', cls: 'ok', blocked: false, inspectable: false };
    }
    if (sync === 'switchable') return { text: '可同步加入', cls: 'sync', blocked: false, inspectable: false };
    if (sync === 'combinable') return { text: '需合成拓展包', cls: 'pack', blocked: true, inspectable: true };
    if (sync === 'missing') return { text: '缺少拓展包', cls: 'pack', blocked: true, inspectable: true };
    return { text: '校验不同', cls: 'ver', blocked: true, inspectable: true };
  }
  function roomCode(code) { return String(code || '').replace(/^T(.{4})(.{4})(.{4})(.{4})$/, 'T-$1-$2-$3-$4'); }
  /* 从一段文字里认出完整房间码（可以带横杠、空格，前后有别的字也行），认不出返回空 */
  function findRoomCode(text) {
    var m = /(?:^|[^0-9A-Z])T((?:[ -]*[0-9A-F]){16})(?![0-9A-F])/i.exec(String(text || ''));
    return m ? 'T' + m[1].replace(/[ -]/g, '').toUpperCase() : '';
  }
  /* 边输边排成 T-0123-4567-89AB-CDEF */
  function groupRoomCode(text) {
    var body = String(text || '').toUpperCase().replace(/[^0-9A-FT]/g, '').replace(/T/g, '').slice(0, 16);
    return body ? 'T-' + body.match(/.{1,4}/g).join('-') : /^\s*T/i.test(text) ? 'T' : '';
  }
  /* 能进的排前面（已同步公开 > 已同步口令 > 可一键同步拓展包），不可加入的按希望程度往后排 */
  var LOBBY_ORDER = { ok: 0, lock: 1, sync: 2, wait: 3, run: 4, full: 5, pack: 6, ver: 7 };
  function sortRooms(rooms) {
    return rooms.map(function (r, i) { return { r: r, i: i, k: LOBBY_ORDER[lobbyStatus(r).cls] }; })
      .sort(function (a, b) { return a.k - b.k || (b.r.players || 0) - (a.r.players || 0) || a.i - b.i; })
      .map(function (x) { return x.r; });
  }
  function ownRoom(mine) {
    return '<div class="lobby-mine lobby-mine-' + esc(mine.state) + (mine.state === 'open' && !mine.ready ? ' lobby-mine-wait' : '') + '">' +
      '<i></i><div class="lobby-main"><div class="lobby-mine-name"><span>你开的房间</span><b translate="no">' + esc(mine.name) + '</b></div>' +
      '<div class="lobby-meta">' + esc(mine.detail) + '</div></div>' +
      (mine.state === 'open' && mine.code ? '<div class="lobby-code"><span>' + esc(roomCode(mine.code)) + '</span>' +
        '<button class="btn-ghost" data-lobby="copyCode" data-code="' + esc(mine.code) + '">复制房间码</button></div>' : '') + '</div>';
  }
  function lobbyPackBar(L) {
    var en = document.documentElement.lang === 'en-US';
    var activePack = lobbyActivePack();
    var label = packName(activePack, en);
    return '<div class="lobby-packbar">' +
      '<div class="lobby-packbar-main">' +
      '<span class="lobby-packbar-cap">当前拓展包</span>' +
      '<strong class="lobby-pack-badge' + (activePack ? ' is-exp' : '') + '">' + esc(label) + '</strong>' +
      (L.version ? '<span class="lobby-packbar-ver" translate="no">' + esc(versionText(L.version)) + '</span>' : '') +
      '</div>' +
      '<span class="lobby-packbar-note">联机双方必须同步相同拓展包与版本</span>' +
      '<button type="button" class="btn-ghost" data-lobby="openPacks">切换拓展包</button>' +
      '</div>';
  }
  function lobbySyncOverlay(L) {
    var r = L.confirmRoom;
    if (!r) return '';
    var en = document.documentElement.lang === 'en-US';
    var activePack = lobbyActivePack();
    var myLabel = packName(activePack, en);
    var hostLabel = lobbyRoomPackLabel(r, en);
    var sync = r.syncState || (r.sameVersion ? 'synced' : 'mismatch');
    var canJoin = sync === 'synced' || sync === 'switchable';
    var bannerCls = sync === 'synced' ? 'ok' : sync === 'switchable' ? 'switch' : 'err';
    var missingList = Array.isArray(r.missingSingles) && r.missingSingles.length
      ? r.missingSingles.map(function (k) { return packSingleName(k, en); }).join(' + ')
      : hostLabel;
    var statusText = sync === 'synced'
      ? '拓展包与资源校验完全一致，确认后即可启动游戏并加入房间。'
      : sync === 'switchable'
        ? '本地已安装相同拓展包且资源校验一致。确认后将自动切换为目标拓展包（并改用对应独立联机存档）。'
        : sync === 'combinable'
          ? '本地已安装所需单拓展包，请先在拓展包设置中合成组合包后再加入该房间。'
          : sync === 'missing'
            ? '本地尚未安装房主使用的拓展包（缺少：' + missingList + '），请先前往拓展包设置下载或导入。'
            : (r.syncMessage || '双方拓展包或模组版本校验不一致，请同步后再加入。');
    var checkText = sync === 'switchable'
      ? '我已确认将拓展包同步切换为「' + hostLabel + '」并知晓会使用该拓展包的独立联机存档'
      : '我已确认当前拓展包「' + hostLabel + '」与房主一致，准备加入房间';
    var actionBtn = '';
    if (canJoin) {
      actionBtn = '<button type="button" class="btn-ghost primary" data-lobby="commitJoin"' + (L.confirmChecked ? '' : ' disabled') + '>' +
        (sync === 'switchable' ? '确认切换并加入游戏' : '确认已同步，加入游戏') + '</button>';
    } else if (sync === 'combinable') {
      actionBtn = '<button type="button" class="btn-ghost primary" data-lobby="openPacksTarget" data-pack="' + esc(r.roomPack || '') + '">前往合成拓展包</button>';
    } else if (sync === 'missing' || (sync === 'mismatch' && r.roomPack)) {
      actionBtn = '<button type="button" class="btn-ghost primary" data-lobby="openPacksTarget" data-pack="">前往拓展包设置</button>';
    } else if (sync === 'mismatch' && !r.roomPack) {
      actionBtn = '<button type="button" class="btn-ghost primary" data-lobby="checkUpdate">检查本体更新</button>';
    }
    return '<div class="lobby-sync-mask" role="dialog" aria-modal="true" aria-label="确认同步拓展包">' +
      '<div class="lobby-sync-card">' +
        '<div class="lobby-sync-head">' +
          '<div><h3>确认同步拓展包</h3><p><b translate="no">' + esc(r.name || '') + '</b> · <span>房主</span> <span translate="no">' + esc(r.host || '—') + '</span> · ' + esc(String(r.players || 1) + '/' + String(r.max || 4)) + '</p></div>' +
          '<button type="button" class="lobby-icon-btn" data-lobby="cancelConfirm" aria-label="取消">' + lobbyIcon('close') + '</button>' +
        '</div>' +
        '<div class="lobby-sync-grid">' +
          '<div class="lobby-sync-col"><span>房主拓展包</span><strong>' + esc(hostLabel) + '</strong><small translate="no">' + esc(versionText(r.version || '')) + '</small></div>' +
          '<div class="lobby-sync-arrow" aria-hidden="true">' + (sync === 'synced' ? '=' : '⇄') + '</div>' +
          '<div class="lobby-sync-col"><span>本地当前拓展包</span><strong>' + esc(myLabel) + '</strong><small translate="no">' + esc(versionText(L.version || '')) + '</small></div>' +
        '</div>' +
        '<div class="lobby-sync-banner ' + bannerCls + '">' + esc(statusText) +
          (sync === 'mismatch' && r.localPackVersion && r.localPackVersion !== L.version
            ? '<div class="lobby-sync-sub" translate="no">本地目标包校验：' + esc(versionText(r.localPackVersion)) + '</div>' : '') +
        '</div>' +
        (canJoin && r.locked
          ? '<label class="lobby-sync-pass"><span>房间口令</span><input class="inp" id="lobbyConfirmPass" type="password" maxlength="32" placeholder="请输入房主设置的房间口令" value="' + esc(L.confirmPass || '') + '"></label>'
          : '') +
        (canJoin
          ? '<label class="lobby-sync-check"><input type="checkbox" id="lobbyConfirmCheck" data-lobby="toggleConfirm"' + (L.confirmChecked ? ' checked' : '') + '><span>' + esc(checkText) + '</span></label>'
          : '<div class="lobby-sync-blocked">未完成拓展包同步前无法加入该房间</div>') +
        '<div class="lobby-sync-foot">' +
          '<button type="button" class="btn-ghost" data-lobby="cancelConfirm">取消</button>' +
          actionBtn +
        '</div>' +
      '</div></div>';
  }

  function openLobby() {
    dropModal();
    lobbyState = {
      view: 'list', loading: true, error: '', rooms: [], version: '', activePack: packs.active || '',
      joining: null, query: '', remoteQuery: '', fresh: true,
      hostConfirmed: false, confirmRoom: null, confirmChecked: false, confirmPass: '',
    };
    var mask = el('div', 'modal-mask');
    mask.id = 'modalMask';
    var dlg = el('div', 'set-dialog sky-page');
    dlg.id = 'lobbyDialog';
    dlg.setAttribute('role', 'dialog');
    dlg.setAttribute('aria-modal', 'true');
    dlg.setAttribute('aria-label', '联机大厅');
    dlg.innerHTML = '<button class="set-close" data-lobby="close" aria-label="关闭">' + CONTROL_SVG.close + '</button>' +
      skyMenu('data-lobby', [['list', '公开房间', 'party'], ['host', '开房邀请好友', 'plus'], ['code', '输入房间码', 'key']]) +
      '<div class="set-content"></div>';
    mask.appendChild(dlg);
    document.getElementById('app').appendChild(mask);
    applySettingsBackdrop();
    renderLobby();
    bridge.lobby.list();
  }

  /* 玩家写的名字：不参与翻译，引号跟着界面语言走 */
  function quoteName(name) {
    var en = document.documentElement.lang === 'en-US';
    return '<b translate="no">' + (en ? ' “' : '「') + esc(name) + (en ? '”' : '」') + '</b>';
  }

  function filterLobby() {
    var dlg = document.getElementById('lobbyDialog');
    if (!dlg) return;
    var typed = (lobbyState.query || '').trim(), query = typed.toLowerCase();
    var code = findRoomCode(typed).toLowerCase(), remote = lobbyState.remoteQuery || '';
    var onlyOpen = !!loadStore().lobbyJoinable;
    var matches = [], blocked = 0;
    dlg.querySelectorAll('.lobby-room').forEach(function (row, index) {
      var room = lobbyState.rooms[index];
      var match = !query || [room.name, room.host, room.id, room.code].some(function (value) {
        return String(value || '').toLowerCase().indexOf(code || query) !== -1;
      });
      row.hidden = true;
      /* 要口令的房间知道口令就能进，仍算可加入 */
      if (match && onlyOpen && lobbyStatus(room).blocked) blocked++;
      else if (match) matches.push(row);
    });
    var count = matches.length, pages = Math.max(1, Math.ceil(count / 20));
    var page = Math.max(0, Math.min(lobbyState.page || 0, pages - 1));
    lobbyState.page = page;
    matches.slice(page * 20, page * 20 + 20).forEach(function (row) { row.hidden = false; });
    var pager = dlg.querySelector('#lobbyPages');
    if (pager) {
      pager.hidden = pages <= 1;
      var buttons = '<button class="btn-ghost" data-lobby="page" data-page="' + (page - 1) + '"' + (page === 0 ? ' disabled' : '') + ' aria-label="上一页">‹</button>';
      var shown = [];
      for (var p = 0; p < pages; p++) {
        if (p !== 0 && p !== pages - 1 && Math.abs(p - page) > 2) continue;
        if (shown.length && p - shown[shown.length - 1] > 1) buttons += '<span>…</span>';
        shown.push(p);
        buttons += '<button class="btn-ghost' + (p === page ? ' primary' : '') + '" data-lobby="page" data-page="' + p + '"' + (p === page ? ' aria-current="page"' : '') + '>' + (p + 1) + '</button>';
      }
      pager.innerHTML = buttons + '<button class="btn-ghost" data-lobby="page" data-page="' + (page + 1) + '"' + (page + 1 === pages ? ' disabled' : '') + ' aria-label="下一页">›</button><span>每页 20 个</span>';
    }
    var total = dlg.querySelector('#lobbyResults');
    if (total) {
      var open = lobbyState.rooms.filter(function (r) { return !lobbyStatus(r).blocked; }).length;
      total.textContent = !lobbyState.rooms.length ? '' : (query && query !== remote.toLowerCase()) || onlyOpen ? count + ' / ' + lobbyState.rooms.length
        : lobbyState.rooms.length + ' 个，' + open + ' 个可加入';
    }
    /* 本地没搜到想要的，才需要去 Steam 按完整房间名查；填的是房间码就直接用房间码找 */
    var goAct = remote && (!query || query === remote.toLowerCase()) ? 'clearSearch' : !query || lobbyState.loading ? '' : code ? 'findCode' : 'searchRemote';
    var goHtml = goAct === 'clearSearch' ? '<span>返回全部房间</span>' : goAct === 'findCode' ? '<span>用房间码查找并加入</span>'
      : '<span>从 Steam 查找</span>' + quoteName(typed);
    dlg.querySelectorAll('.lobby-go').forEach(function (go) {
      /* 列表空着时中间已经有同一个按钮，标题行就不再放 */
      go.hidden = !goAct || (!count && !!go.closest('.lobby-listhead'));
      go.setAttribute('data-lobby', goAct);
      if (goAct && go.getAttribute('data-shown') !== goHtml) { go.setAttribute('data-shown', goHtml); go.innerHTML = goHtml; }
    });
    var empty = dlg.querySelector('#lobbyNoMatch');
    if (empty) {
      empty.hidden = count > 0;
      empty.querySelector('p').textContent = blocked ? '找到 ' + blocked + ' 个房间，但现在都不能加入' : '列表里没有匹配的房间';
      empty.querySelector('small').hidden = !!blocked || goAct !== 'searchRemote';
      empty.querySelector('[data-lobby="onlyOpen"]').hidden = !blocked;
      if (blocked) empty.querySelector('.lobby-go').hidden = true;
    }
    var only = dlg.querySelector('.lobby-only');
    if (only) {
      only.setAttribute('aria-checked', String(onlyOpen));
      only.querySelector('.sw').classList.toggle('on', onlyOpen);
    }
    var list = dlg.querySelector('.lobby-list');
    if (list) list.hidden = count === 0;
  }

  document.addEventListener('input', function (e) {
    if (e.target.id === 'lobbyConfirmPass') { lobbyState.confirmPass = e.target.value; return; }
    if (e.target.id === 'lobbyCode') { typeLobbyCode(e.target, /^delete/.test(e.inputType || '')); return; }
    if (e.target.id !== 'lobbySearch') return;
    lobbyState.query = e.target.value;
    lobbyState.page = 0;
    filterLobby();
    var list = document.querySelector('.lobby-list');
    if (list) list.scrollTop = 0;
  });

  /* 房间码输入框：粘贴整段聊天文字也能认出来；边输边分组，下面一行说还差几位 */
  function typeLobbyCode(input, deleting) {
    var found = findRoomCode(input.value), odd = !found && /[^0-9A-FT\s-]/i.test(input.value);
    /* 光标在末尾才重排，改中间的字和往回删时不打扰 */
    if (!found && !odd && !deleting && input.selectionStart === input.value.length) {
      input.value = groupRoomCode(input.value);
      found = findRoomCode(input.value);
    } else if (found) input.value = roomCode(found);
    var size = input.value.replace(/[^0-9A-F]/gi, '').length;
    var hint = document.getElementById('lobbyCodeHint'), go = document.querySelector('[data-lobby="findCode"]');
    hint.textContent = !input.value.trim() ? '粘贴整段聊天文字也行，会自动认出房间码'
      : found ? '房间码完整，按回车加入' : odd ? '没认出房间码：应该是 T 开头，后面 16 位数字或 A–F' : '还差 ' + (16 - size) + ' 位';
    hint.className = 'lobby-code-hint' + (found ? ' ok' : odd ? ' bad' : '');
    go.disabled = !found;
  }

  var LOBBY_TAGS = [
    '微光', '余烬', '暗月', '星辉', '薄雾', '流萤', '霜降', '绯红',
    '幽蓝', '苍白', '残响', '孤影', '晨曦', '暮色', '沉眠', '破晓'
  ];
  var LOBBY_PLACES = [
    '宁姆格福', '史东薇尔', '啜泣半岛', '利耶尼亚', '雷亚卢卡利亚', '卡利亚城寨',
    '盖利德', '红狮子城', '亚坛高原', '火山官邸', '王城罗德尔', '巨人山顶',
    '化圣雪原', '米凯拉圣树', '法姆亚兹拉', '灰城罗德尔', '希芙拉河', '永恒之城',
    '腐败湖', '深根底层', '圆桌厅堂', '幽影之地', '幽影城', '黑夜裂隙'
  ];
  function randomLobbyNum() {
    return String(Math.floor(Math.random() * 10000)).padStart(4, '0');
  }
  function randomLobbyPlace(exclude) {
    var pool = exclude && LOBBY_PLACES.length > 1 ? LOBBY_PLACES.filter(function (p) { return p !== exclude; }) : LOBBY_PLACES;
    return pool[Math.floor(Math.random() * pool.length)];
  }
  function buildLobbyPresetName(tag, place, num) {
    var t = LOBBY_TAGS.indexOf(tag) >= 0 ? tag : LOBBY_TAGS[0];
    var p = LOBBY_PLACES.indexOf(place) >= 0 ? place : LOBBY_PLACES[0];
    var n = /^\d{4}$/.test(String(num || '')) ? String(num) : randomLobbyNum();
    return t + ' · ' + p + ' #' + n;
  }

  function renderLobby() {
    var dlg = document.getElementById('lobbyDialog');
    if (!dlg) return;
    var searchFocused = document.activeElement && document.activeElement.id === 'lobbySearch';
    var searchSelection = searchFocused ? [document.activeElement.selectionStart, document.activeElement.selectionEnd] : null;
    var L = lobbyState;
    var draftTag = dlg.querySelector('#lobbyTag');
    if (draftTag) {
      L.draft = {
        tag: draftTag.value,
        place: dlg.querySelector('#lobbyPlace').value,
        num: dlg.querySelector('#lobbyNum').value,
        max: dlg.querySelector('#lobbyMax').value,
        password: dlg.querySelector('#lobbyPassword').value
      };
    }
    var draftCode = dlg.querySelector('#lobbyCode');
    if (draftCode) L.code = draftCode.value;
    var last = loadStore().lobbyHost || {};
    var draft = L.draft || {
      tag: LOBBY_TAGS.indexOf(last.tag) >= 0 ? last.tag : LOBBY_TAGS[0],
      place: LOBBY_PLACES.indexOf(last.place) >= 0 ? last.place : randomLobbyPlace(),
      num: randomLobbyNum(),
      max: last.max || 4,
      password: ''
    };
    if (LOBBY_TAGS.indexOf(draft.tag) < 0) draft.tag = LOBBY_TAGS[0];
    if (LOBBY_PLACES.indexOf(draft.place) < 0) draft.place = randomLobbyPlace();
    if (!/^\d{4}$/.test(String(draft.num || ''))) draft.num = randomLobbyNum();
    L.draft = draft;
    var fresh = L.fresh; L.fresh = false;
    var html = skyHeader(L.view === 'host' ? '开房邀请好友' : L.view === 'code' ? '输入房间码' : '联机大厅') +
      '<div class="sky-body lobby-body">';
    var en = document.documentElement.lang === 'en-US';
    var activePack = lobbyActivePack();
    var activePackName = packName(activePack, en);
    html += lobbyPackBar(L);
    if (L.view === 'host') {
      if (L.mine) html += ownRoom(L.mine);
      var previewName = buildLobbyPresetName(draft.tag, draft.place, draft.num);
      html += '<label class="set-row"><div class="label">房间词缀</div><div class="ctrl"><select class="inp" id="lobbyTag">' +
        LOBBY_TAGS.map(function (t) { return '<option value="' + esc(t) + '"' + (t === draft.tag ? ' selected' : '') + '>' + esc(t) + '</option>'; }).join('') +
        '</select></div></label>' +
        '<div class="set-row"><div class="label">主题代号</div><div class="ctrl lobby-preset-ctrl"><select class="inp" id="lobbyPlace" aria-label="主题代号">' +
        LOBBY_PLACES.map(function (p) { return '<option value="' + esc(p) + '"' + (p === draft.place ? ' selected' : '') + '>' + esc(p) + '</option>'; }).join('') +
        '</select><button type="button" class="btn-ghost" data-lobby="rerollName">随机</button></div></div>' +
        '<div class="set-row"><div class="label">房间名预览</div><div class="ctrl"><div class="lobby-name-preview" id="lobbyNamePreview">' + esc(previewName) + '</div><input type="hidden" id="lobbyNum" value="' + esc(draft.num) + '"></div></div>' +
        '<div class="set-row"><div class="label">人数上限</div><div class="ctrl"><div class="seg" role="radiogroup" aria-label="人数上限">' +
        [2, 3, 4, 5, 6].map(function (n) { return '<button type="button" role="radio" aria-checked="' + (n === Number(draft.max)) + '" class="' + (n === Number(draft.max) ? 'on' : '') + '" data-lobby="max" data-value="' + n + '" aria-label="' + n + ' 人">' + n + '</button>'; }).join('') +
        '</div><input type="hidden" id="lobbyMax" value="' + esc(String(Number(draft.max) || 4)) + '"></div></div>' +
        '<label class="set-row"><div class="label">房间口令<span class="hint">填写后不参与快速加入，好友输入口令后才能加入</span></div>' +
        '<div class="ctrl"><input class="inp" id="lobbyPassword" maxlength="32" type="password" placeholder="留空则无需口令" value="' + esc(draft.password) + '"></div></label>' +
        '<div class="lobby-actions"><button class="btn-ghost primary" data-lobby="create">开房并启动游戏</button></div>' +
        '<div class="set-group-title">好友怎么进来</div>' +
        '<ol class="lobby-steps"><li>点「开房并启动游戏」，等游戏进到大赐福</li>' +
        '<li>在游戏里用联机道具开放世界，这之前好友连不上</li>' +
        '<li>切回大厅，复制房间码发给好友；别人也能在公开房间里看到它</li></ol>' +
        '<p class="sky-note lobby-steam" role="note">' + esc(steamReminder) + '</p>';
    } else if (L.view === 'code') {
      html += '<div class="lobby-code-row"><input class="inp lobby-code-input" id="lobbyCode" aria-label="房间码" aria-describedby="lobbyCodeHint" spellcheck="false" autocomplete="off" placeholder="T-0123-4567-89AB-CDEF" value="' + esc(L.code || '') + '">' +
        '<button class="btn-ghost primary" data-lobby="findCode" disabled>查找并加入</button></div>' +
        '<p class="lobby-code-hint" id="lobbyCodeHint" role="status"></p>' +
        '<div class="set-group-title">找不到房间时</div>' +
        '<ul class="lobby-steps"><li>请房主确认已经进入游戏，并用联机道具开放了世界</li>' +
        '<li>双方的模组版本和拓展包要一样，查找房间码后会先弹出拓展包同步确认</li><li>房主重新开房后，房间码会变</li></ul>' +
        '<p class="sky-note lobby-steam" role="note">' + esc(steamReminder) + '</p>';
    } else {
      var off = L.loading ? ' disabled' : '', remote = L.remoteQuery || '';
      if (L.mine) html += ownRoom(L.mine);
      html += '<div class="sky-tools"><span class="sky-search">' + lobbyIcon('search') +
        '<input class="inp" id="lobbySearch" maxlength="80" aria-label="搜索房间" placeholder="搜索标签、房间名或房间码" value="' + esc(L.query || '') + '">' +
        '<button class="lobby-clear" data-lobby="clearSearch" aria-label="清空搜索" title="清空"' + off + '>' + lobbyIcon('close') + '</button></span>' +
        '<button class="btn-ghost sky-square' + (L.loading ? ' spin' : '') + '" data-lobby="refresh" aria-label="刷新" title="刷新"' + off + '>' + lobbyIcon('refresh') + '</button>' +
        '<button class="btn-ghost primary lobby-quick" data-lobby="quick" title="自动匹配当前拓展包下未开局的公开队伍"' + off + '>快速加入</button></div>' +
        '<div class="set-group-title lobby-listhead"><span>' + (remote ? 'Steam 查找结果' : '公开房间') + '</span><span id="lobbyResults" aria-live="polite"></span>' +
        '<button type="button" class="lobby-go" hidden></button>' +
        '<button type="button" class="lobby-only" role="switch" aria-checked="false" data-lobby="onlyOpen"><span>仅显示可加入</span><i class="sw"></i></button></div>';
      if (L.error) {
        html += '<div class="lobby-empty">' + lobbyIcon('alert') + '<p>' + esc(L.error) + '</p><button class="btn-ghost" data-lobby="refresh">重试</button></div>';
      } else if (L.loading && (!L.rooms.length || remote)) {
        html += '<ul class="lobby-skeleton" aria-label="正在向 Steam 查询房间">' + [0, 1, 2, 3, 4, 5].map(function () { return '<li><span><b></b><em></em></span><i></i><u></u></li>'; }).join('') + '</ul>';
      } else if (!L.rooms.length) {
        html += remote
          ? '<div class="lobby-empty">' + lobbyIcon('search') + '<p><span>Steam 上没有叫这个名字的房间</span>' + quoteName(remote) + '</p><small>房间名要和房主填的完全一样</small><button class="btn-ghost" data-lobby="clearSearch">返回全部房间</button></div>'
          : '<div class="lobby-empty">' + lobbyIcon('party') + '<p>暂时没有公开房间</p><button class="btn-ghost primary" data-lobby="host">开一个房间</button></div>';
      } else {
        html += '<ul class="lobby-list' + (fresh ? ' fresh' : '') + '">' + L.rooms.map(function (r, index) {
          var status = lobbyStatus(r);
          var sync = r.syncState || (r.sameVersion ? 'synced' : 'mismatch');
          var packTagCls = sync === 'synced' ? 'ok' : sync === 'switchable' ? 'sync' : 'err';
          var packTagText = lobbyRoomPackLabel(r, en) + (sync === 'switchable' ? ' · 可同步' : sync === 'combinable' ? ' · 需合成' : sync === 'missing' ? ' · 未安装' : sync === 'mismatch' ? ' · 校验不同' : '');
          var seats = '';
          for (var n = 0; n < Math.min(Number(r.max) || 0, 8); n++) seats += '<i' + (n < r.players ? ' class="on"' : '') + '></i>';
          var actionHtml = '';
          if (!status.blocked) {
            actionHtml = '<button class="btn-ghost primary" data-lobby="join" data-id="' + esc(r.id) + '">' +
              (sync === 'switchable' ? '同步并加入' : r.locked ? '输入口令' : '加入') + '</button>';
          } else if (status.inspectable) {
            actionHtml = '<button class="btn-ghost" data-lobby="inspectSync" data-id="' + esc(r.id) + '" title="' + esc(r.syncMessage || '') + '">' +
              (sync === 'combinable' ? '去合成' : sync === 'missing' ? '查看同步' : '校验不同') + '</button>';
          } else {
            actionHtml = '<span class="lobby-pill ' + status.cls + '"' + (r.roomError || r.joinError ? ' title="' + esc(r.roomError || r.joinError) + '"' : '') + '>' + status.text + '</span>';
          }
          return '<li class="lobby-room' + (status.blocked ? ' off' : '') + '" style="--i:' + Math.min(index, 12) + '">' +
            '<div class="lobby-main"><div class="lobby-name">' + (r.locked ? lobbyIcon('lock') : '') + '<span>' + esc(r.name) + '</span>' +
            '<em class="lobby-pack-tag ' + packTagCls + '">' + esc(packTagText) + '</em></div>' +
            '<div class="lobby-meta"><span>房主</span> <span translate="no">' + esc(r.host || '—') + '</span> · <span>' + esc(r.state || '大赐福') + '</span>' +
            (r.sameVersion || !r.version ? '' : ' · <span translate="no">' + esc(versionText(r.version)) + '</span>') + '</div></div>' +
            '<div class="lobby-seats" title="' + r.players + ' / ' + r.max + ' 人">' + seats + '<b>' + r.players + '/' + r.max + '</b></div>' +
            (r.code ? '<button class="lobby-icon-btn" data-lobby="copyCode" data-code="' + esc(r.code) + '" aria-label="复制房间码" title="复制房间码 ' + esc(roomCode(r.code)) + '">' + lobbyIcon('copy') + '</button>' : '<i></i>') +
            actionHtml +
            '</li>';
        }).join('') + '</ul><div class="lobby-empty" id="lobbyNoMatch" hidden>' + lobbyIcon('search') + '<p></p><small>列表只有一部分房间，知道完整房间名可以直接去 Steam 查</small>' +
          '<button class="btn-ghost" data-lobby="onlyOpen">显示全部</button><button type="button" class="btn-ghost lobby-go" hidden></button></div>';
      }
      html += '<div class="lobby-foot">' + (L.version ? '<span class="lobby-ver"><span>当前版本</span> <span translate="no">' + esc(versionText(L.version)) + '</span></span>' : '') +
        '<span role="note">' + (L.limited ? '房间太多，这里没有列全；找不到就搜完整房间名。' : esc(steamReminder)) + '</span><div id="lobbyPages" class="lobby-pages"></div></div>';
    }
    if (L.confirmRoom) html += lobbySyncOverlay(L);
    if (L.busy) html += '<div class="lobby-busy" role="status"><i></i><span>' + esc(L.busyText || '正在确认房间与拓展包状态') + '</span><span>关闭大厅可取消</span></div>';
    html += '</div>';
    /* 只换右侧内容：左栏和星光画布留着，页签的星芒才能滑过去 */
    var content = dlg.querySelector('.set-content');
    content.innerHTML = html;
    dlg.querySelectorAll('.set-tab').forEach(function (tab) {
      tab.disabled = !!L.busy || !!L.confirmRoom || (tab.getAttribute('data-tab-key') === 'host' && L.loading);
    });
    skySelect(dlg, L.view);
    if (L.busy) content.querySelectorAll('button, input, select').forEach(function (node) { node.disabled = true; });
    filterLobby();
    var codeInput = dlg.querySelector('#lobbyCode');
    if (codeInput && !L.busy && !L.confirmRoom) typeLobbyCode(codeInput);
    var focus = (L.confirmRoom && dlg.querySelector('#lobbyConfirmPass')) || (searchFocused && !L.confirmRoom && dlg.querySelector('#lobbySearch')) || (!L.confirmRoom && dlg.querySelector('#lobbyCode'));
    if (focus) focus.focus();
    if (focus && focus.id === 'lobbySearch' && searchSelection) focus.setSelectionRange(searchSelection[0], searchSelection[1]);
  }

  document.addEventListener('change', function (e) {
    if (!document.getElementById('lobbyDialog')) return;
    if (e.target.id === 'lobbyTag' || e.target.id === 'lobbyPlace') {
      var tagEl = document.getElementById('lobbyTag');
      var placeEl = document.getElementById('lobbyPlace');
      var numEl = document.getElementById('lobbyNum');
      var previewEl = document.getElementById('lobbyNamePreview');
      if (tagEl && placeEl && numEl && previewEl) {
        lobbyState.draft = lobbyState.draft || {};
        lobbyState.draft.tag = tagEl.value;
        lobbyState.draft.place = placeEl.value;
        lobbyState.draft.num = numEl.value;
        previewEl.textContent = buildLobbyPresetName(tagEl.value, placeEl.value, numEl.value);
      }
    } else if (e.target.id === 'lobbyConfirmCheck') {
      lobbyState.confirmChecked = !!e.target.checked;
      var commitBtn = document.querySelector('#lobbyDialog [data-lobby="commitJoin"]');
      if (commitBtn) commitBtn.disabled = !lobbyState.confirmChecked;
    }
  });

  document.addEventListener('click', function (e) {
    var b = e.target.closest('[data-lobby]');
    if (!b || !document.getElementById('lobbyDialog')) return;
    var act = b.getAttribute('data-lobby');
    var L = lobbyState;
    if (act === 'toggleConfirm') return;
    if (act === 'close') { closeModal(); return; }
    if (L.busy || b.disabled) return;
    if (act === 'openPacks') {
      packDraft = null;
      openSettings('expansions');
      bridge.expansion.list();
      return;
    }
    if (act === 'openPacksTarget') {
      var target = b.getAttribute('data-pack') || '';
      packDraft = target || null;
      openSettings('expansions');
      bridge.expansion.list();
      return;
    }
    if (act === 'checkUpdate') {
      closeModal();
      checkUpdates();
      return;
    }
    if (act === 'cancelConfirm') {
      L.confirmRoom = null; L.confirmChecked = false; L.confirmPass = '';
      renderLobby();
      return;
    }
    if (act === 'commitJoin') {
      var cr = L.confirmRoom;
      if (!cr) return;
      if (!L.confirmChecked) { toast('请先勾选确认同步拓展包后再加入', 'warn'); return; }
      var passEl = document.getElementById('lobbyConfirmPass');
      var pass = passEl ? (passEl.value || '') : (L.confirmPass || '');
      if (cr.locked && !pass) { toast('请输入房间密码', 'warn'); if (passEl) passEl.focus(); return; }
      L.confirmPass = pass;
      L.busy = true;
      L.busyText = cr.syncState === 'switchable' ? '正在同步拓展包并启动游戏' : '正在核验拓展包并加入房间';
      renderLobby();
      bridge.lobby.join(cr.id, pass, { confirmSync: true, targetPack: cr.roomPack || '' });
      return;
    }
    if (act === 'copyCode') {
      var code = roomCode(b.getAttribute('data-code'));
      if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(code).then(function () { toast('房间码已复制', 'success'); }, function () { toast('复制失败，请选中房间码手动复制', 'warn'); });
      else toast('请选中房间码手动复制', 'info');
      return;
    }
    if (act === 'max') {
      document.getElementById('lobbyMax').value = b.getAttribute('data-value');
      b.parentNode.querySelectorAll('button').forEach(function (node) { node.classList.toggle('on', node === b); node.setAttribute('aria-checked', String(node === b)); });
      return;
    }
    if (act === 'code') { L.view = 'code'; renderLobby(); return; }
    if (act === 'quick') { L.busy = true; L.busyText = '正在匹配当前拓展包的公开队伍'; renderLobby(); bridge.lobby.quick(); return; }
    if (act === 'findCode') {
      var codeBox = document.getElementById('lobbyCode');
      var code = findRoomCode(codeBox ? codeBox.value : L.query);
      if (!code) { toast('请粘贴完整房间码', 'warn'); return; }
      L.busy = true; L.busyText = '正在用房间码查找并核对拓展包'; renderLobby(); bridge.lobby.code(code); return;
    }
    if (act === 'page') {
      var nextPage = Number(b.getAttribute('data-page'));
      if (!Number.isInteger(nextPage) || nextPage < 0) return;
      L.page = nextPage; filterLobby();
      var pageList = document.querySelector('.lobby-list'); if (pageList) pageList.scrollTop = 0;
      return;
    }
    if (act === 'onlyOpen') {
      saveStore({ lobbyJoinable: !loadStore().lobbyJoinable });
      L.page = 0; filterLobby();
      var openList = document.querySelector('.lobby-list'); if (openList) openList.scrollTop = 0;
      return;
    }
    if (act === 'searchRemote') {
      if (L.loading) return;
      var query = (L.query || '').trim();
      if (!query) { toast('请填写完整房间名', 'warn'); return; }
      L.remoteQuery = query; L.loading = true; L.error = ''; renderLobby(); bridge.lobby.list(query); return;
    }
    if (act === 'clearSearch') {
      if (L.loading) return;
      L.query = ''; L.page = 0;
      /* 只是本地筛选就不用再问 Steam；看的是 Steam 查找结果才需要取回完整列表 */
      if (!L.remoteQuery) { renderLobby(); return; }
      L.remoteQuery = ''; L.rooms = []; L.loading = true; L.error = ''; renderLobby(); bridge.lobby.list(); return;
    }
    if (act === 'refresh') { if (L.loading) return; L.loading = true; L.error = ''; renderLobby(); bridge.lobby.list(L.remoteQuery || ''); return; }
    if (act === 'host') { L.view = 'host'; renderLobby(); return; }
    if (act === 'list') { L.view = 'list'; renderLobby(); return; }
    if (act === 'rerollName') {
      var curTagEl = document.getElementById('lobbyTag');
      var curPlaceEl = document.getElementById('lobbyPlace');
      var curNumEl = document.getElementById('lobbyNum');
      var curPreviewEl = document.getElementById('lobbyNamePreview');
      var nextTag = curTagEl ? curTagEl.value : LOBBY_TAGS[0];
      var nextPlace = randomLobbyPlace(curPlaceEl ? curPlaceEl.value : '');
      var nextNum = randomLobbyNum();
      L.draft = L.draft || {};
      L.draft.tag = nextTag; L.draft.place = nextPlace; L.draft.num = nextNum;
      if (curPlaceEl) curPlaceEl.value = nextPlace;
      if (curNumEl) curNumEl.value = nextNum;
      if (curPreviewEl) curPreviewEl.textContent = buildLobbyPresetName(nextTag, nextPlace, nextNum);
      return;
    }
    if (act === 'create') {
      var tag = (document.getElementById('lobbyTag') || {}).value || '';
      var place = (document.getElementById('lobbyPlace') || {}).value || '';
      var num = (document.getElementById('lobbyNum') || {}).value || '';
      var name = buildLobbyPresetName(tag, place, num);
      if (LOBBY_TAGS.indexOf(tag) < 0 || LOBBY_PLACES.indexOf(place) < 0 || !/^\d{4}$/.test(num)) {
        toast('请从预设标签和主题代号中选择房间名', 'warn'); return;
      }
      var max = parseInt(document.getElementById('lobbyMax').value, 10) || 4;
      saveStore({ lobbyHost: { tag: tag, place: place, max: max } });   /* 下次开房记住标签和代号；口令不记 */
      bridge.lobby.host({
        name: name,
        tag: tag,
        place: place,
        num: num,
        max: max,
        password: document.getElementById('lobbyPassword').value || '',
        confirmedExpansion: true,
        expectedExpansion: lobbyActivePack(),
      });
      L.busy = true; L.busyText = '正在核验拓展包并准备房间'; renderLobby();
      return;
    }
    var id = b.getAttribute('data-id');
    var room = L.rooms.filter(function (r) { return r.id === id; })[0];
    if (!room) return;
    if (act === 'inspectSync') {
      L.confirmRoom = room; L.confirmChecked = false; L.confirmPass = '';
      renderLobby();
      return;
    }
    var st = lobbyStatus(room);
    if (st.blocked) return;
    if (act === 'join') {
      L.busy = true; L.busyText = '正在核对房间与拓展包状态'; renderLobby();
      bridge.lobby.join(id, '', { confirmSync: false });
      return;
    }
  });
  document.addEventListener('keydown', function (e) {
    if (e.key !== 'Enter' || e.isComposing || e.target.id === 'lobbySearch' || !document.getElementById('lobbyDialog')) return;
    if (lobbyState.confirmRoom) {
      var commit = document.querySelector('#lobbyDialog [data-lobby="commitJoin"]');
      if (commit && !commit.disabled) commit.click();
      return;
    }
    var confirm = Array.prototype.find.call(document.querySelectorAll('[data-lobby="create"], [data-lobby="findCode"]'), function (button) { return button.offsetParent !== null && !button.disabled; });
    if (confirm) confirm.click();
  });

  function closeWikiOverlay() {
    var ov = document.getElementById('wikiOverlay');
    if (ov && !ov.classList.contains('off')) leave(ov, function () { ov.classList.add('off'); });
  }

  function openWikiOverlay() {
    closeModal();
    closeWorkshop();
    var ov = document.getElementById('wikiOverlay');
    if (ov) {
      ov.classList.remove('off', 'leaving', 'wiki-enter');
      ov.inert = false;
      void ov.offsetWidth;
      ov.classList.add('wiki-enter');
      return;
    }
    ov = el('div', 'wiki-overlay wiki-enter');
    ov.id = 'wikiOverlay';
    ov.innerHTML =
      '<div class="wiki-head" data-drag>' +
        '<div class="wiki-head-left">' +
          '<span class="wiki-head-cn">Wiki 百科</span>' +
        '</div>' +
        '<div class="wiki-head-right">' +
          '<button type="button" class="btn-ghost wiki-ext-btn">在浏览器中打开</button>' +
          '<button type="button" class="modal-close wiki-close" aria-label="关闭">' + CONTROL_SVG.close + '</button>' +
        '</div>' +
      '</div>' +
      '<div class="wiki-body">' +
        '<iframe class="wiki-frame" src="wiki/index.html" title="Wiki"></iframe>' +
      '</div>';
    ov.querySelector('.wiki-ext-btn').addEventListener('click', function () {
      if (bridge.openExternal) bridge.openExternal('https://wiki.paper2gal.com');
      else if (bridge.settings && bridge.settings.action) bridge.settings.action('openWiki');
    });
    ov.querySelector('.wiki-close').addEventListener('click', closeWikiOverlay);
    var frame = ov.querySelector('.wiki-frame');
    frame.addEventListener('load', function () {
      try {
        var doc = frame.contentDocument;
        if (doc && doc.head && !doc.getElementById('towerWikiEmbedStyle')) {
          var st = doc.createElement('style');
          st.id = 'towerWikiEmbedStyle';
          st.textContent =
            '::-webkit-scrollbar{width:6px;height:6px}' +
            '::-webkit-scrollbar-track{background:transparent}' +
            '::-webkit-scrollbar-thumb{background:rgba(216,178,108,.30);border-radius:999px}' +
            '::-webkit-scrollbar-thumb:hover{background:rgba(236,204,136,.55)}';
          doc.head.appendChild(st);
        }
        if (frame.contentWindow) {
          frame.contentWindow.addEventListener('keydown', function (ev) {
            if (ev.key === 'Escape') closeWikiOverlay();
          });
        }
      } catch (_) {}
    });
    document.getElementById('app').appendChild(ov);
  }

  var fbProgressCreep = null;
  var fbProgressVal = 0;

  function stopFeedbackCreep() {
    if (fbProgressCreep) { clearInterval(fbProgressCreep); fbProgressCreep = null; }
  }

  function setFeedbackProgress(pct, label, stateClass) {
    var ov = document.getElementById('feedbackOverlay');
    if (!ov) return;
    var wrap = ov.querySelector('#fbProgress');
    var fill = ov.querySelector('#fbProgressFill');
    var stage = ov.querySelector('#fbProgressStage');
    var num = ov.querySelector('#fbProgressPct');
    if (!wrap || !fill) return;
    fbProgressVal = Math.max(0, Math.min(100, Math.round(pct || 0)));
    wrap.className = 'fb-progress' + (stateClass ? ' ' + stateClass : ' is-active');
    fill.style.width = fbProgressVal + '%';
    if (stage && label) stage.textContent = label;
    if (num) num.textContent = fbProgressVal + '%';
  }

  function startFeedbackCreep(cap) {
    stopFeedbackCreep();
    fbProgressCreep = setInterval(function () {
      if (!document.getElementById('feedbackOverlay')) { stopFeedbackCreep(); return; }
      if (fbProgressVal < cap) {
        var step = Math.max(1, Math.round((cap - fbProgressVal) * 0.14));
        setFeedbackProgress(Math.min(cap, fbProgressVal + step), null, 'is-active');
      }
    }, 320);
  }

  function closeFeedbackModal() {
    stopFeedbackCreep();
    leave(document.getElementById('feedbackOverlay'));
  }

  function openFeedbackModal() {
    stopFeedbackCreep();
    var old = document.getElementById('feedbackOverlay');
    if (old) old.remove();
    var ov = el('div', 'fb-overlay');
    ov.id = 'feedbackOverlay';
    ov.innerHTML =
      '<div class="fb-card" role="dialog" aria-modal="true" aria-labelledby="fbTitle">' +
        '<div class="fb-head">' +
          '<div class="fb-head-titles">' +
            '<span class="fb-title-cn" id="fbTitle">游戏问题反馈</span>' +
          '</div>' +
          '<button type="button" class="modal-close fb-close" aria-label="关闭">' + CONTROL_SVG.close + '</button>' +
        '</div>' +
        '<div class="fb-body">' +
          '<label class="fb-field">' +
            '<span class="fb-label"><span>具体问题描述</span><em class="fb-req" id="fbDescReq">必填</em></span>' +
            '<textarea class="fb-textarea" id="fbDesc" rows="5" maxlength="4000" placeholder="请尽量说明触发场景、使用的职业/拓展包/加载器、单人还是联机、以及闪退或异常现象…"></textarea>' +
          '</label>' +
          '<label class="fb-field">' +
            '<span class="fb-label"><span>补充到已有反馈编号</span><em class="fb-opt">可选 · 联机队友填房主编号可免写描述</em></span>' +
            '<input class="fb-input" id="fbIssueNum" type="text" maxlength="10" placeholder="例如 31 或 #31（新建反馈请留空）">' +
          '</label>' +
          '<label class="fb-field">' +
            '<span class="fb-label"><span>QQ 联系方式</span><em class="fb-opt">可选 · 仅作者可见</em></span>' +
            '<input class="fb-input" id="fbQq" type="text" maxlength="32" placeholder="选填 QQ 号，方便作者回访核对细节">' +
          '</label>' +
          '<div class="fb-toggle-row">' +
            '<div class="fb-toggle-text">' +
              '<strong>附带近期游戏日志与闪退记录</strong>' +
              '<span>自动脱敏路径用户名与 SteamID，不含角色存档与联机密码</span>' +
            '</div>' +
            '<button type="button" class="sw on" id="fbIncludeLogs" role="switch" aria-checked="true"></button>' +
          '</div>' +
          '<div class="fb-progress off" id="fbProgress">' +
            '<div class="fb-progress-head">' +
              '<span class="fb-progress-stage" id="fbProgressStage">准备中…</span>' +
              '<span class="fb-progress-pct" id="fbProgressPct" translate="no">0%</span>' +
            '</div>' +
            '<div class="fb-progress-track"><span class="fb-progress-fill" id="fbProgressFill"></span></div>' +
          '</div>' +
          '<div class="fb-status off" id="fbStatus" role="status"></div>' +
        '</div>' +
        '<div class="fb-foot">' +
          '<button type="button" class="btn-ghost" id="fbLocalBtn">仅打包到本地</button>' +
          '<button type="button" class="btn-ghost primary" id="fbSubmitBtn">一键提交</button>' +
        '</div>' +
      '</div>';

    ov.addEventListener('click', function (e) {
      if (e.target === ov) closeFeedbackModal();
    });
    ov.querySelector('.fb-close').addEventListener('click', closeFeedbackModal);

    var includeBtn = ov.querySelector('#fbIncludeLogs');
    var includeLogs = true;
    includeBtn.addEventListener('click', function () {
      includeLogs = !includeLogs;
      includeBtn.classList.toggle('on', includeLogs);
      includeBtn.setAttribute('aria-checked', includeLogs ? 'true' : 'false');
    });

    function setBusy(busy, label) {
      var submitBtn = ov.querySelector('#fbSubmitBtn');
      var localBtn = ov.querySelector('#fbLocalBtn');
      submitBtn.disabled = busy;
      localBtn.disabled = busy;
      submitBtn.textContent = busy ? (label || '正在提交…') : '一键提交';
    }

    var issueNumEl = ov.querySelector('#fbIssueNum');
    var descReqEl = ov.querySelector('#fbDescReq');
    if (issueNumEl && descReqEl) {
      issueNumEl.addEventListener('input', function () {
        var hasNum = /^#?\d{1,6}$/.test(String(issueNumEl.value || '').trim());
        descReqEl.textContent = hasNum ? '补充模式可留空' : '必填';
        descReqEl.className = hasNum ? 'fb-opt' : 'fb-req';
      });
    }

    function send(localOnly) {
      var descEl = ov.querySelector('#fbDesc');
      var qqEl = ov.querySelector('#fbQq');
      var statusEl = ov.querySelector('#fbStatus');
      var desc = String(descEl.value || '').trim();
      var qq = String(qqEl.value || '').trim();
      var rawIssue = String((issueNumEl && issueNumEl.value) || '').trim();
      var cleanIssue = rawIssue.replace(/^#/, '');
      if (rawIssue && !/^\d{1,6}$/.test(cleanIssue)) {
        statusEl.className = 'fb-status is-err';
        statusEl.textContent = '反馈编号格式无效，请填纯数字（例如 31）或留空新建。';
        if (issueNumEl) issueNumEl.focus();
        return;
      }
      if (!cleanIssue && desc.length < 4) {
        statusEl.className = 'fb-status is-err';
        statusEl.textContent = '请填写至少 4 个字的具体问题描述（或填入房主的反馈编号补充队友日志）。';
        descEl.focus();
        return;
      }
      statusEl.className = 'fb-status off';
      fbProgressVal = 0;
      setFeedbackProgress(12, localOnly ? '正在打包反馈文件…' : '正在整理脱敏日志…', 'is-active');
      startFeedbackCreep(localOnly ? 80 : 88);
      setBusy(true, localOnly ? '打包中…' : '上传中…');
      bridge.settings.action('submitFeedback', {
        description: desc,
        qq: qq,
        issueNumber: cleanIssue,
        includeLogs: includeLogs,
        localOnly: !!localOnly,
      });
    }

    ov.querySelector('#fbSubmitBtn').addEventListener('click', function () { send(false); });
    ov.querySelector('#fbLocalBtn').addEventListener('click', function () { send(true); });
    document.getElementById('app').appendChild(ov);
    setTimeout(function () {
      var d = document.getElementById('fbDesc');
      if (d) d.focus();
    }, 60);
  }

  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape') {
      if (document.querySelector('.ws-detail[open],#updateAnnouncement[open]')) return;
      if (document.querySelector('#feedbackOverlay:not(.leaving)')) { closeFeedbackModal(); return; }
      var wiki = document.getElementById('wikiOverlay');
      if (wiki && !wiki.matches('.off,.leaving')) { closeWikiOverlay(); return; }
      if (document.querySelector('#lobbyDialog') && lobbyState.confirmRoom) {
        if (!lobbyState.busy) { lobbyState.confirmRoom = null; lobbyState.confirmChecked = false; lobbyState.confirmPass = ''; renderLobby(); }
        return;
      }
      if (document.querySelector('#modalMask:not(.leaving)')) closeModal();
      else closeWorkshop();
    }
  });

  /* ---------------- 初始化 ---------------- */
  /* ================= 设置弹窗 =================
     结构与几何对齐官方 .hyp-setting-dialog / .hyp-settings：
       左侧 .hyp-settings__menu（239px，深一层底）
       右侧 .hyp-settings__content（标题 18px，行距按 Element Plus 的 14/20）
     内容全部由 config 的 settings 段驱动，两套配置各自不同。
     逻辑暂未实装：改值只更新本地状态并重绘，方便先看效果。
     ============================================ */
  var setState = {};      /* 当前值 */
  var setTab = null;      /* 当前分类 */

  function settingsCfg() {
    return CFG.settings || { title: '设置', tabs: [] };
  }

  /* 任何设置项变动都走这里：落盘 -> 本地生效 -> 通知宿主 */
  function onSettingChange(key, value) {
    if (!key) return;
    var patch = {};
    patch[key] = value;
    /* 无缝联机的设置（含联机密码）只写游戏目录里的配置，不留在页面存储里 */
    if (key.indexOf('ersc.') !== 0) saveStore(patch);
    setState[key] = value;
    if (key === 'settingsBackdrop') { applySettingsBackdrop(); return; }
    if (key === 'background') {   /* 主页与全屏页（设置/大厅/工坊）同步切换，不用告诉宿主 */
      var bgGame = gameOf(state.game);
      if (bgGame) applyBackground(chosenBackground(bgGame), 0, bgGame.scrim === true, bgGame.vignette);
      applySettingsBackdrop();
      return;
    }
    loadRuntime();
    applyLocalSettings();
    bridge.settings.change(key, value);
  }

  /* 全屏页（设置、联机大厅、创意工坊）背景的明暗档位与主题场景：样式按 data-backdrop / data-scene 取（astral-theme.css） */
  var BACKDROPS = { '鲜明': 'vivid', '适中': 'normal', '压暗': 'dim', '纯色': 'plain' };
  var SCENES = { '星夜': 'astral', '黄金树': 'erdtree' };
  function applySettingsBackdrop() {
    var store = loadStore();
    var level = BACKDROPS[store.settingsBackdrop] || 'normal';
    var scene = SCENES[store.background] || 'astral';
    document.documentElement.setAttribute('data-scene', scene);
    document.querySelectorAll('.sky-page').forEach(function (dlg) {
      dlg.setAttribute('data-backdrop', level);
      dlg.setAttribute('data-scene', scene);
    });
  }

  function initSetState() {
    setState = {};
    var saved = loadStore();
    (settingsCfg().tabs || []).forEach(function (tb) {
      (tb.groups || []).forEach(function (g) {
        (g.rows || []).forEach(function (r) {
          /* 配置里的 value 是默认值；本地存过的优先（这就是持久化生效的地方） */
          if (r.key) {
            /* 存过的选项后来被删掉时（如主页背景的「誓约」「职业」）回到默认 */
            var gone = r.type === 'seg' && r.options && r.options.indexOf(saved[r.key]) === -1;
            setState[r.key] = (r.key in saved) && !gone ? saved[r.key] : r.value;
          }
        });
      });
    });
  }

  function actionButton(it) {
    var b = el('button', 'btn-ghost' + (it.primary ? ' primary' : ''), esc(it.text || ''));
    b.addEventListener('click', function () {
      if (it.action === 'openFeedback') { openFeedbackModal(); return; }
      bridge.settings.action(it.action);
      if (it.href) bridge.openExternal(it.href);
      if (it.action === 'checkUpdate') checkUpdates();
    });
    return b;
  }

  /* 改键：点一下再按键。键名与 src/options.rs 的 KEYS 一致 */
  var KEY_CODES = {
    ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right',
    ControlLeft: 'LeftCtrl', ControlRight: 'RightCtrl', ShiftLeft: 'LeftShift', ShiftRight: 'RightShift',
    AltLeft: 'LeftAlt', AltRight: 'RightAlt', NumpadEnter: 'NumEnter', NumpadMultiply: 'NumMultiply',
    NumpadSubtract: 'NumSubtract', NumpadAdd: 'NumAdd', NumpadDecimal: 'NumDecimal', NumpadDivide: 'NumDivide',
    BracketLeft: 'LeftBracket', BracketRight: 'RightBracket', Minus: 'Minus', Equal: 'Equal',
    Semicolon: 'Semicolon', Quote: 'Apostrophe', Comma: 'Comma', Period: 'Period',
    Slash: 'Slash', Backslash: 'Backslash', Backquote: 'Grave',
  };
  var KEY_LABELS = {
    LeftBracket: '[', RightBracket: ']', Minus: '-', Equal: '=',
    Semicolon: ';', Apostrophe: "'", Comma: ',', Period: '.',
    Slash: '/', Backslash: '\\', Grave: '~',
  };
  'Backspace Tab Enter Space Home End Insert Delete PageUp PageDown Pause ScrollLock'.split(' ')
    .forEach(function (k) { KEY_CODES[k] = k; });
  function keyName(code) {
    if (KEY_CODES[code]) return KEY_CODES[code];
    var m = /^(?:Key([A-Z])|Digit(\d)|(F(?:[1-9]|1[0-2])))$/.exec(code);
    if (m) return m[1] || m[2] || m[3];
    m = /^Numpad(\d)$/.exec(code);
    return m ? 'Num' + m[1] : null;
  }
  function keyLabel(v) { return !v || v === 'None' ? '未设置' : (KEY_LABELS[v] || String(v)); }
  var stopKeyCapture = null;
  function keyControl(r, box) {
    var btn = el('button', 'key-btn', esc(keyLabel(setState[r.key])));
    var clear = el('button', 'key-clear', CONTROL_SVG.close);
    clear.title = '清除按键';
    clear.setAttribute('aria-label', '清除按键');
    function paint() {
      btn.textContent = keyLabel(setState[r.key]);
      btn.classList.toggle('unset', keyLabel(setState[r.key]) === '未设置');
      clear.hidden = keyLabel(setState[r.key]) === '未设置';
    }
    function set(v) { onSettingChange(r.key, v); paint(); }
    btn.addEventListener('click', function () {
      if (stopKeyCapture) stopKeyCapture();
      btn.classList.add('listening');
      btn.textContent = '请按键，Esc 取消';
      function onKey(e) {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (e.code !== 'Escape') {
          var name = keyName(e.code);
          if (!name) { toast('这个键不能用，换一个', 'warn'); return; }
          stop();
          set(name);
          return;
        }
        stop();
      }
      function onDown(e) { if (e.target !== btn) stop(); }
      function stop() {
        document.removeEventListener('keydown', onKey, true);
        document.removeEventListener('mousedown', onDown, true);
        stopKeyCapture = null;
        btn.classList.remove('listening');
        paint();
      }
      stopKeyCapture = stop;
      document.addEventListener('keydown', onKey, true);
      document.addEventListener('mousedown', onDown, true);
    });
    clear.addEventListener('click', function () { set('None'); });
    paint();
    box.appendChild(clear);
    box.appendChild(btn);
  }

  function rowControl(r) {
    var box = el('div', 'ctrl');
    var v = r.key ? setState[r.key] : r.value;

    if (r.type === 'switch') {
      var sw = el('button', 'sw' + (v ? ' on' : ''));
      sw.setAttribute('role', 'switch');
      sw.setAttribute('aria-checked', v ? 'true' : 'false');
      sw.addEventListener('click', function () {
        setState[r.key] = !setState[r.key];
        sw.classList.toggle('on', !!setState[r.key]);
        sw.setAttribute('aria-checked', setState[r.key] ? 'true' : 'false');
        onSettingChange(r.key, setState[r.key]);
      });
      box.appendChild(sw);

    } else if (r.type === 'check') {
      /* 复选框：label 在右侧 */
      var cb = el('label', 'cbx');
      cb.innerHTML =
        '<input type="checkbox"' + (v ? ' checked' : '') + '>' +
        '<span class="box"><svg viewBox="0 0 12 12"><path d="M2 6.4l2.6 2.6L10 3.4" ' +
        'fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" ' +
        'stroke-linejoin="round"/></svg></span>' +
        (r.text ? '<span>' + esc(r.text) + '</span>' : '');
      var inp = cb.querySelector('input');
      inp.addEventListener('change', function () {
        setState[r.key] = inp.checked;
        onSettingChange(r.key, inp.checked);
      });
      box.appendChild(cb);

    } else if (r.type === 'key') {
      keyControl(r, box);

    } else if (r.type === 'input') {
      var tx = el('input', 'inp');
      tx.type = r.numeric ? 'number' : 'text';
      if (r.numeric) { tx.min = r.min; tx.max = r.max; tx.step = 1; }
      tx.value = v == null ? '' : v;
      if (r.placeholder) tx.placeholder = r.placeholder;
      tx.addEventListener('change', function () {
        if (r.numeric && (!/^\d+$/.test(tx.value) || +tx.value < r.min || +tx.value > r.max)) {
          toast('请输入 ' + r.min + '～' + r.max + ' 的整数百分比', 'warn');
          return;
        }
        setState[r.key] = tx.value;
        onSettingChange(r.key, tx.value);
      });
      tx.addEventListener('keydown', function (e) {
        if (e.key === 'Enter') { e.preventDefault(); tx.blur(); }
      });
      box.appendChild(tx);
      if (r.unit) box.appendChild(el('span', 'unit', esc(r.unit)));

    } else if (r.type === 'select') {
      var sel = el('div', 'sel');
      var btn = el('button', 'sel-btn', esc(String(v)));
      var list = el('div', 'sel-list');
      (r.options || []).forEach(function (o) {
        var it = el('button', 'sel-item' + (o === v ? ' on' : ''), esc(String(o)));
        it.setAttribute('data-value', o);
        it.addEventListener('click', function (e) {
          e.stopPropagation();
          setState[r.key] = o;
          btn.textContent = o;
          sel.classList.remove('open');
          Array.prototype.forEach.call(list.children, function (c) {
            c.classList.toggle('on', c === it);
          });
          onSettingChange(r.key, o);
        });
        list.appendChild(it);
      });
      btn.addEventListener('click', function (e) {
        e.stopPropagation();
        var was = sel.classList.contains('open');
        document.querySelectorAll('.sel.open').forEach(function (s) {
          s.classList.remove('open');
        });
        if (!was) {
          sel.classList.remove('open-up');
          sel.classList.add('open');
          var bounds = sel.closest('.set-body').getBoundingClientRect();
          var menu = list.getBoundingClientRect();
          sel.classList.toggle('open-up', menu.bottom > bounds.bottom && menu.top > bounds.top + menu.height);
        }
      });
      sel.appendChild(btn);
      sel.appendChild(list);
      box.appendChild(sel);

    } else if (r.type === 'seg') {
      var seg = el('div', 'seg');
      (r.options || []).forEach(function (o) {
        var b = el('button', o === v ? 'on' : '', esc(String(o)));
        b.setAttribute('data-value', o);
        b.addEventListener('click', function () {
          setState[r.key] = o;
          Array.prototype.forEach.call(seg.children, function (c) {
            c.classList.toggle('on', c === b);
          });
          onSettingChange(r.key, o);
        });
        seg.appendChild(b);
      });
      box.appendChild(seg);

    } else if (r.type === 'slider') {
      var sl = el('input', 'slider');
      sl.type = 'range';
      sl.min = r.min != null ? r.min : 0;
      sl.max = r.max != null ? r.max : 100;
      sl.value = v;
      var num = el('span', 'value', v + (r.unit || ''));
      sl.addEventListener('input', function () {
        num.textContent = sl.value + (r.unit || '');
        setState[r.key] = +sl.value;
      });
      box.appendChild(sl);
      box.appendChild(num);

    } else if (r.type === 'button') {
      var bb = el('button', 'btn-ghost' + (r.primary ? ' primary' : ''), esc(r.text || ''));
      bb.addEventListener('click', function () {
        bridge.settings && bridge.settings.action && bridge.settings.action(r.action);
        if (r.href) bridge.openExternal(r.href);
        /* 本地也跑一遍，没宿主时能看到效果 */
        if (r.action === 'checkUpdate') checkUpdates();
        if (r.action === 'clearCache') {
          setState.cacheUsed = '0 B';
          renderSettings();
        }
      });
      box.appendChild(bb);

    } else if (r.type === 'buttons') {
      (r.items || []).forEach(function (it) { box.appendChild(actionButton(it)); });

    } else if (r.type === 'static') {
      var value = el('span', 'value', esc(String(v)));
      box.appendChild(value);
      (r.items || []).forEach(function (it) { box.appendChild(actionButton(it)); });
    }
    return box;
  }

  /* 额外 DLL 插件列表：数据由宿主推送（setState.plugins），开关与移除交回宿主处理 */
  function pluginRows(grp) {
    var list = setState.plugins || [];
    if (!list.length) {
      grp.appendChild(el('div', 'set-row', '<div class="label">还没有插件<span class="hint">' +
        '用下面的按钮添加；插件会复制进模组目录的 plugins 文件夹，更新不会动它</span></div>'));
      return;
    }
    list.forEach(function (p) {
      var row = el('div', 'set-row plugin-row');
      row.setAttribute('data-plugin-path', p.path || '');
      var file = p.path.split(/[\\/]/).pop();
      var name = p.name || file;
      var meta = [p.author || (p.repo && p.repo.split('/')[0]), p.version && 'v' + p.version.replace(/^v/i, '')].filter(Boolean);
      var label = el('div', 'label', '<strong translate="no">' + esc(name) + '</strong>' +
        '<span class="plugin-meta"><span>' + (p.repo ? '创意工坊' : '本地添加') + '</span>' +
        (meta.length ? '<span translate="no"> · ' + esc(meta.join(' · ')) + '</span>' : '') + '</span>' +
        (name !== file ? '<span class="plugin-file" translate="no">' + esc(file) + '</span>' : '') +
        (p.exists ? '' : '<span class="plugin-missing">（文件不见了，启动时会跳过）</span>'));
      label.title = [p.repo, p.path].filter(Boolean).join('\n');
      row.appendChild(label);
      var box = el('div', 'ctrl');
      var sw = el('button', 'sw' + (p.enabled ? ' on' : ''));
      sw.setAttribute('role', 'switch');
      sw.setAttribute('aria-checked', p.enabled ? 'true' : 'false');
      sw.setAttribute('aria-label', '启用 ' + name);
      sw.addEventListener('click', function () {
        p.enabled = !p.enabled;
        sw.classList.toggle('on', p.enabled);
        sw.setAttribute('aria-checked', p.enabled ? 'true' : 'false');
        bridge.settings.action('togglePlugin', { path: p.path, enabled: p.enabled });
      });
      var rm = el('button', 'btn-ghost', '移除');
      rm.addEventListener('click', function () {
        bridge.settings.action('removePlugin', { path: p.path });
      });
      box.appendChild(sw);
      box.appendChild(rm);
      row.appendChild(box);
      grp.appendChild(row);
    });
  }

  function aboutBlock() {
    var S = settingsCfg();
    var wrap = el('div', '');
    var b = el('div', 'about-block');
    var mark = S.appIcon ? esc(S.appIcon) : 'assets/icons/logo-app.svg';
    b.innerHTML =
      '<img class="mark" src="' + mark + '" alt="">' +
      '<div><div class="name">' + esc(S.appName || CFG.app.name || '') + '</div>' +
      '<div class="ver">整合包 ' + esc(setState.version || '—') + ' · 启动器 ' +
      esc(setState.launcherVersion || '—') + '</div></div>';
    wrap.appendChild(b);
    if (S.links && S.links.length) {
      var lk = el('div', 'about-links');
      lk.innerHTML = S.links.map(function (l) {
        return '<a data-href="' + esc(l.href || '') + '" data-act="' + esc(l.action || '') + '">' +
          esc(l.label) + '</a>';
      }).join('　·　');
      lk.addEventListener('click', function (e) {
        var a = e.target.closest('a');
        if (!a) return;
        if (a.getAttribute('data-href')) bridge.openExternal(a.getAttribute('data-href'));
        else if (a.getAttribute('data-act')) bridge.settings.action(a.getAttribute('data-act'));
      });
      wrap.appendChild(lk);
    }
    if (S.copyright) {
      var cp = el('div', 'about-links');
      cp.style.marginTop = '10px';
      cp.textContent = S.copyright;
      wrap.appendChild(cp);
    }
    return wrap;
  }

  function erGlyph(paths, fill) {
    return '<svg viewBox="0 0 24 24" aria-hidden="true" fill="' + (fill ? 'currentColor' : 'none') +
      '" stroke="currentColor" stroke-width="1.45" stroke-linejoin="round" stroke-linecap="round">' + paths + '</svg>';
  }

  var ER_TAB_ICONS = {
    /* 游戏：手柄 */
    game: erGlyph(
      '<path d="M6.4 8.5H17.6A4.2 4.2 0 0 1 21.7 13.7L21 17.2A2.3 2.3 0 0 1 17.1 18.3L14.9 16.1H9.1L6.9 18.3A2.3 2.3 0 0 1 3 17.2L2.3 13.7A4.2 4.2 0 0 1 6.4 8.5Z"/>' +
      '<path d="M7.8 11.1V14.1M6.3 12.6H9.3"/>' +
      '<circle cx="15.3" cy="11.8" r="0.85" fill="currentColor" stroke="none"/>' +
      '<circle cx="17.5" cy="13.4" r="0.85" fill="currentColor" stroke="none"/>'
    ),
    /* 拓展包：多层叠加菱形 */
    expansions: erGlyph(
      '<path d="M12 3.2L20.8 8.2L12 13.2L3.2 8.2Z"/>' +
      '<path d="M3.2 12.6L12 17.6L20.8 12.6"/>' +
      '<path d="M3.2 16.8L12 21.4L20.8 16.8"/>'
    ),
    /* 插件：拼图模块 */
    plugins: erGlyph(
      '<path d="M9.6 5.2A2.2 2.2 0 1 1 14 5.2H17.4A1.6 1.6 0 0 1 19 6.8V10.1A2.2 2.2 0 1 1 19 14.5V17.8A1.6 1.6 0 0 1 17.4 19.4H6.6A1.6 1.6 0 0 1 5 17.8V14.4A2.1 2.1 0 1 0 5 10.2V6.8A1.6 1.6 0 0 1 6.6 5.2H9.6Z"/>'
    ),
    /* 联机：多人同行 */
    coop: erGlyph(
      '<circle cx="9.2" cy="8.2" r="3.1"/>' +
      '<path d="M3.2 19.4C3.7 16 6.1 14.2 9.2 14.2C12.3 14.2 14.7 16 15.2 19.4"/>' +
      '<circle cx="16.5" cy="9.2" r="2.3"/>' +
      '<path d="M16.2 14.3C18.6 14.6 20.4 16.2 20.8 19"/>'
    ),
    /* 更新：双弧同步刷新 */
    update: erGlyph(
      '<path d="M19.8 10.8A7.9 7.9 0 0 0 6.4 5.6L4.2 7.8"/>' +
      '<path d="M4.2 4.2V7.8H7.8"/>' +
      '<path d="M4.2 13.2A7.9 7.9 0 0 0 17.6 18.4L19.8 16.2"/>' +
      '<path d="M19.8 19.8V16.2H16.2"/>'
    ),
    /* 问题修复：扳手 */
    troubleshoot: erGlyph(
      '<path d="M14.9 6.1A4.6 4.6 0 0 0 8.8 12.2L4.2 16.8A1.8 1.8 0 0 0 6.8 19.4L11.4 14.8A4.6 4.6 0 0 0 17.5 8.7L15 11.2L12.4 8.6Z"/>'
    ),
    /* 常规：三轨偏好滑块 */
    general: erGlyph(
      '<path d="M4 6.8H7.5M11.5 6.8H20"/>' +
      '<circle cx="9.5" cy="6.8" r="2"/>' +
      '<path d="M4 12H13.5M17.5 12H20"/>' +
      '<circle cx="15.5" cy="12" r="2"/>' +
      '<path d="M4 17.2H8.5M12.5 17.2H20"/>' +
      '<circle cx="10.5" cy="17.2" r="2"/>'
    ),
    /* 关于：信息徽章 */
    about: erGlyph(
      '<circle cx="12" cy="12" r="8.5"/>' +
      '<path d="M12 11.2V16.3"/>' +
      '<circle cx="12" cy="8" r="1" fill="currentColor" stroke="none"/>'
    )
  };

  var mapRecoveryState = { loading: false, loaded: false, failed: false, totalScanned: 0, items: [] };
  var mapRecoveryTimer = null;

  function formatRecoveryTime(ms, fallback) {
    if (!ms || typeof ms !== 'number') return fallback || '';
    var diff = Math.max(0, Date.now() - ms);
    var min = Math.floor(diff / 60000);
    if (min < 1) return '刚刚';
    if (min < 60) return min + ' 分钟前';
    var hr = Math.floor(min / 60);
    if (hr < 24) return hr + ' 小时前';
    var day = Math.floor(hr / 24);
    if (day < 7) return day + ' 天前';
    return fallback || '';
  }

  function requestMapRecoveryScan() {
    mapRecoveryState.loading = true;
    mapRecoveryState.failed = false;
    if (mapRecoveryTimer) { clearTimeout(mapRecoveryTimer); mapRecoveryTimer = null; }
    var box = document.getElementById('mapRecoveryBox');
    if (box) renderMapRecovery(box);
    if (bridge.settings && bridge.settings.action) {
      bridge.settings.action('scanMapSaves');
    }
    mapRecoveryTimer = setTimeout(function () {
      mapRecoveryTimer = null;
      if (mapRecoveryState.loading) {
        mapRecoveryState.loading = false;
        mapRecoveryState.failed = true;
        var b = document.getElementById('mapRecoveryBox');
        if (b) renderMapRecovery(b);
      }
    }, 4000);
  }

  function renderMapRecovery(box) {
    if (!box) return;
    box.innerHTML = '';

    var bar = el('div', 'mr-bar');
    bar.appendChild(el('div', 'mr-desc',
      '找出卡在选地图界面的存档。修复前先备份，不动装备和进度。'));
    var tools = el('div', 'mr-tools');
    var rescan = el('button', 'btn-ghost mr-tool-btn', mapRecoveryState.loading ? '扫描中…' : '重新扫描');
    rescan.disabled = !!mapRecoveryState.loading;
    rescan.addEventListener('click', requestMapRecoveryScan);
    var manual = el('button', 'btn-ghost mr-tool-btn', '手动选择…');
    manual.addEventListener('click', function () {
      if (bridge.settings && bridge.settings.action) bridge.settings.action('repairMapSave');
    });
    tools.appendChild(rescan);
    tools.appendChild(manual);
    bar.appendChild(tools);
    box.appendChild(bar);

    if (mapRecoveryState.loading && !mapRecoveryState.loaded) {
      box.appendChild(el('div', 'mr-empty', '<span class="mr-empty-title">正在扫描旅程记录…</span>'));
      return;
    }

    if (mapRecoveryState.failed && !mapRecoveryState.loaded) {
      box.appendChild(el('div', 'mr-empty',
        '<span class="mr-empty-title">扫描没有响应</span>' +
        '<span class="mr-empty-sub">更新启动器后再试，或点「手动选择…」自己选存档</span>'));
      return;
    }

    var items = mapRecoveryState.items || [];
    if (!items.length) {
      var sub = mapRecoveryState.totalScanned > 0
        ? '已扫描 ' + mapRecoveryState.totalScanned + ' 份存档，都不需要修复'
        : '没有找到爬塔存档';
      box.appendChild(el('div', 'mr-empty',
        '<span class="mr-empty-title">没有卡住的存档</span>' +
        '<span class="mr-empty-sub">' + esc(sub) + '</span>'));
      return;
    }

    var list = el('div', 'mr-list');
    items.forEach(function (item) {
      var st = item.status || 'ready';
      var card = el('div', 'mr-card mr-' + st);

      var info = el('div', 'mr-info');
      var badgeText = st === 'ready' ? '可修复' : st === 'paused' ? '已暂存待恢复' : '暂不可修';
      var rel = formatRecoveryTime(item.mtimeMs, item.mtime);
      var envParts = String(item.env || 'Steam').split(' · ').map(function (part) {
        return '<span>' + esc(part) + '</span>';
      }).join(' · ');
      var timeHtml = '';
      if (rel && item.mtime && rel !== item.mtime) {
        timeHtml = ' · <span>' + esc(rel) + '</span> <span translate="no">(' + esc(item.mtime) + ')</span>';
      } else if (item.mtime || rel) {
        timeHtml = ' · <span' + (item.mtime ? ' translate="no"' : '') + '>' + esc(item.mtime || rel) + '</span>';
      }

      info.innerHTML =
        '<div class="mr-head">' +
          '<span class="mr-class">' + esc(item.className || '未知职业') + '</span>' +
          '<span class="mr-progress"><span>第 ' + esc(String(item.act || 1)) + ' 幕</span> · <span>第 ' + esc(String(item.layer || 0)) + ' 层</span></span>' +
          '<span class="mr-badge">' + badgeText + '</span>' +
        '</div>' +
        '<div class="mr-meta"><span>槽位 ' + esc(String(item.slot || 1)) + '</span> · ' + envParts + timeHtml + '</div>' +
        (st === 'paused' ? '<div class="mr-tip">启动游戏后先单独读入该角色，在大赐福即可继续旅程</div>' : '') +
        (st === 'blocked' && item.reason ? '<div class="mr-reason">' + esc(item.reason) + '</div>' : '');

      var act = el('div', 'mr-act');
      if (st === 'ready') {
        var fixBtn = el('button', 'btn-ghost primary mr-btn', '一键修复');
        var cancelBtn = el('button', 'btn-ghost mr-btn mr-cancel off', '取消');
        var armed = false;
        var armTimer = null;
        function disarm() {
          armed = false;
          if (armTimer) { clearTimeout(armTimer); armTimer = null; }
          fixBtn.textContent = '一键修复';
          cancelBtn.classList.add('off');
        }
        fixBtn.addEventListener('click', function () {
          if (!armed) {
            armed = true;
            fixBtn.textContent = '确认修复';
            cancelBtn.classList.remove('off');
            armTimer = setTimeout(disarm, 6000);
            return;
          }
          disarm();
          fixBtn.disabled = true;
          fixBtn.textContent = '修复中…';
          bridge.settings.action('repairMapSaveByPath', { path: item.path });
        });
        cancelBtn.addEventListener('click', disarm);
        act.appendChild(cancelBtn);
        act.appendChild(fixBtn);
      } else if (st === 'paused') {
        var undoBtn = el('button', 'btn-ghost mr-btn', '撤销暂存');
        undoBtn.addEventListener('click', function () {
          undoBtn.disabled = true;
          undoBtn.textContent = '撤销中…';
          bridge.settings.action('undoMapSaveByPath', { path: item.path });
        });
        act.appendChild(undoBtn);
      }

      card.appendChild(info);
      card.appendChild(act);
      list.appendChild(card);
    });
    box.appendChild(list);
  }

  function syncSettingsTabIndicator(menuList, instant) {
    if (!menuList) return;
    var indicator = menuList.querySelector('.er-tab-indicator');
    var active = menuList.querySelector('.set-tab.on');
    if (!indicator || !active) return;
    if (instant) indicator.classList.add('no-anim');
    indicator.style.transform = 'translateY(' + active.offsetTop + 'px)';
    indicator.style.height = active.offsetHeight + 'px';
    if (instant) {
      void indicator.offsetHeight;
      indicator.classList.remove('no-anim');
    } else {
      indicator.classList.remove('pulse');
      void indicator.offsetWidth;
      indicator.classList.add('pulse');
    }
  }

  function renderSettings(opts) {
    var S = settingsCfg();
    var tabs = S.tabs || [];
    if (!setTab || !tabs.some(function (t) { return t.key === setTab; })) {
      setTab = tabs.length ? tabs[0].key : null;
    }

    var dlg = document.getElementById('setDialog');
    if (!dlg) return;
    if (stopKeyCapture) stopKeyCapture();

    var tabSig = tabs.map(function (t) { return t.key + ':' + (t.dot ? '1' : '0'); }).join('|');
    var existingMenu = dlg.querySelector('.set-menu');
    var reuseMenu = !!(existingMenu && existingMenu.getAttribute('data-tab-sig') === tabSig);
    var animatePanel = !!(opts && opts.animate);

    if (reuseMenu) {
      var menuList = existingMenu.querySelector('.er-menu-list');
      if (menuList) {
        menuList.querySelectorAll('.set-tab').forEach(function (btn) {
          btn.classList.toggle('on', btn.getAttribute('data-tab-key') === setTab);
        });
        syncSettingsTabIndicator(menuList, !animatePanel);
      }
      var oldContent = dlg.querySelector('.set-content');
      if (oldContent) oldContent.remove();
    } else {
      var starsCanvas = dlg.querySelector('.astral-stars-settings');
      dlg.innerHTML = '';
      if (starsCanvas) dlg.appendChild(starsCanvas);

      /* 左侧菜单：金树徽记、页签、底部金枝 */
      var menu = el('div', 'set-menu');
      menu.setAttribute('data-tab-sig', tabSig);
      menu.innerHTML = SKY_CREST +
        '<div class="er-menu-list"><div class="er-tab-indicator no-anim" aria-hidden="true"></div></div>' + SKY_BRANCH;
      var newMenuList = menu.querySelector('.er-menu-list');
      tabs.forEach(function (t) {
        var b = el('button', 'set-tab' + (t.key === setTab ? ' on' : ''));
        b.setAttribute('data-tab-key', t.key);
        b.innerHTML =
          '<span class="er-tab-icon">' + (ER_TAB_ICONS[t.key] || ER_TAB_ICONS.about) + '</span>' +
          '<span class="er-tab-text">' + esc(t.name) + '</span>' +
          (t.dot ? '<i class="dot"></i>' : '');
        b.addEventListener('click', function () {
          if (setTab === t.key) return;
          setTab = t.key;
          if (t.key === 'expansions') { packDraft = null; bridge.expansion.list(); }
          if (t.key === 'troubleshoot') { requestMapRecoveryScan(); }
          renderSettings({ animate: true });
        });
        newMenuList.appendChild(b);
      });
      dlg.appendChild(menu);
      syncSettingsTabIndicator(newMenuList, true);
      requestAnimationFrame(function () { syncSettingsTabIndicator(newMenuList, true); });
    }

    /* 右侧内容 */
    var cur = tabs.filter(function (t) { return t.key === setTab; })[0] || {};
    var content = el('div', 'set-content' + (animatePanel ? ' er-panel-enter' : ''));
    content.setAttribute('data-tab', cur.key);
    content.innerHTML = skyHeader(cur.name, cur.note);
    var body = el('div', 'set-body');

    (cur.groups || []).forEach(function (g) {
      var grp = el('div', 'set-group');
      if (g.title) grp.appendChild(el('div', 'set-group-title', esc(g.title)));
      if (g.note) grp.appendChild(el('div', 'set-group-note', esc(g.note)));
      (g.rows || []).forEach(function (r) {
        if (r.type === 'mapRecovery') {
          var mrBox = el('div', 'mr-box');
          mrBox.id = 'mapRecoveryBox';
          grp.appendChild(mrBox);
          renderMapRecovery(mrBox);
          if (!mapRecoveryState.loading && !mapRecoveryState.loaded) requestMapRecoveryScan();
          return;
        }
        if (r.type === 'troubleshoot') {
          grp.appendChild(troubleshootBlock());
          return;
        }
        if (r.type === 'about') {
          grp.appendChild(aboutBlock());
          return;
        }
        if (r.type === 'plugins') {
          pluginRows(grp);
          return;
        }
        if (r.type === 'expansions') {
          var box = el('div', 'set-expansions');
          grp.appendChild(box);
          renderPackList(box);
          return;
        }
        var row = el('div', 'set-row');
        if (r.key) row.setAttribute('data-key', r.key);
        var textHtml = '<span class="er-row-text">' + esc(r.label) +
          (r.hint ? '<span class="hint">' + esc(r.hint) + '</span>' : '') + '</span>';
        var lab = el('div', 'label', textHtml);
        row.appendChild(lab);
        row.appendChild(rowControl(r));
        grp.appendChild(row);
      });
      body.appendChild(grp);
    });
    content.appendChild(body);

    var closeBtn = dlg.querySelector('.set-close');
    if (closeBtn) {
      dlg.insertBefore(content, closeBtn);
    } else {
      dlg.appendChild(content);
      /* 右上关闭 */
      var cl = el('button', 'set-close');
      cl.setAttribute('aria-label', '关闭');
      cl.innerHTML = CONTROL_SVG.close;
      cl.addEventListener('click', closeModal);
      dlg.appendChild(cl);
    }
  }

  function troubleshootBlock() {
    var box = el('div', 'repair-page');
    box.appendChild(el('p', 'repair-intro', '按现象找解决办法。要替换文件的，先保存并退出游戏。'));
    var cases = [
      ['提示“函数不正确” / MOD 位于 exFAT 磁盘', '已确认 MOD 放在 exFAT 分区可触发“函数不正确”（Incorrect function）。在资源管理器中右键存放 MOD 的盘，点“属性”查看“文件系统”。若为 exFAT，请退出游戏和启动器，将整个 MOD 文件夹复制到 NTFS 分区，在新文件夹里打开启动器再试。若在 NTFS 上仍报错，请点下方“启动器日志”，找到报错那次启动的 stdout.log 和 stderr.log，将两份日志和 MOD 文件夹完整路径一并反馈。', [['启动器日志', 'openLogs']]],
      ['启动未出画面直接闪退 / 崩在 me3_mod_host.dll（并行加载冲突）', '部分电脑上 Windows 的「并行加载（Parallel Loader）」工作线程未分配 TLS，与 ME3（me3_mod_host.dll）或 YAFSML 加载器冲突，导致游戏未出画面即退出。点击下方按钮仅为 eldenring.exe 写入注册表项 MaxLoaderThreads = 1（关闭该游戏的 DLL 并行加载，不影响其他程序，也不修改游戏文件），允许管理员权限后重新启动游戏即可；如需撤销可随时点击「恢复默认」。', [['一键关闭法环并行加载（推荐）', 'loaderThreadsFix'], ['恢复默认', 'loaderThreadsReset'], ['启动器日志', 'openLogs']]],
      ['提示 Existing dinput8.dll detected', '这表示游戏 Game 文件夹里已有 dinput8.dll，加载器为避免覆盖现有文件而停止。先退出游戏，备份该文件并暂时移到 Game 文件夹外，再从启动器重试。它可能来自其他模组加载器，移走后相关模组可能暂时失效；如需恢复，把备份放回原处。只处理所选游戏 Game 目录中的文件，不要删除 Windows 系统目录里的同名文件。', [['启动器日志', 'openLogs']]],
      ['启动失败 / 文件缺失', '先打开启动器日志，查看最近一次启动的错误。确认游戏目录指向包含 eldenring.exe 的 Game 文件夹。文件缺失或损坏可使用校验修复；此操作会按线上版本重新下载文件，本地测试补丁可能被覆盖。', [['启动器日志', 'openLogs'], ['校验并修复文件', 'verify']]],
      ['首次加载慢 / 启动后黑屏', '查看主页的实时加载进度。首次生成本地资源可能需要数分钟，不要连续点击启动。如果长时间停在同一阶段，保存启动器日志后反馈；进度显示的百分比属于当前阶段。', [['启动器日志', 'openLogs']]],
      ['联机大厅找不到房间 / 无法加入', '双方确认整合包和补丁版本一致。房主进入游戏后使用无缝联机道具开启联机，再让队友刷新大厅。房间密码变更后重新开房，不要同时使用旧大厅配置和手动密码。', [['Mod 日志', 'openModLogs']]],
      ['没有 DLC / 出现无法加载的敌人', '在「游戏」设置里选择「没有 DLC」，退出游戏后重新启动。联机队伍里有人没有 DLC 时应使用兼容的同版本补丁。若仍刷出 DLC 敌人，请记录敌人名称，并提供主客机同一次运行的日志。', [['Mod 日志', 'openModLogs']]],
      ['职业选择 / 地图无法操作', '先尝试切出再切回游戏，检查是否有原生菜单或弹窗未关闭。Home 默认是快速结算，会结束本局返回大赐福，不是确认或开局键；检查按键映射是否误触。仍无响应时记录所在页面和操作过程。', [['Mod 日志', 'openModLogs']]],
      ['传送卡加载 / 复活掉虚空 / 商店异常', '请保留发生问题的日志，说明场地、房主或客机、双方版本和触发操作。此类问题需要对应日志定位，校验文件不保证修复。不要反复触发结算或传送来尝试恢复。', [['Mod 日志', 'openModLogs']]]
    ];
    var fixes = {
      log: [['启动器日志', 'openLogs']],
      mod: [['导出反馈包', 'exportFeedback'], ['Mod 日志', 'openModLogs']],
      verify: [['启动器日志', 'openLogs'], ['校验并修复文件', 'verify']],
      update: [['检查更新', 'checkUpdate'], ['启动器日志', 'openLogs']],
      none: []
    };
    var tools = el('div', 'repair-tools');
    tools.appendChild(el('h3', '', '报错与问题解答'));
    var search = el('input', 'repair-search');
    search.type = 'search';
    search.placeholder = '搜索报错、文件名、现象或原编号';
    search.setAttribute('aria-label', search.placeholder);
    tools.appendChild(search);
    var filters = el('div', 'repair-filters');
    tools.appendChild(filters); box.appendChild(tools);
    var cards = [], group = 0;
    function add(item, chapter, origin, aliases) {
      var card = el('details', 'repair-card');
      if (origin) card.dataset.origin = origin;
      card.appendChild(el('summary', '', (origin ? '<span class="repair-id">#' + origin + '</span>' : '') + esc(item[0])));
      card.appendChild(el('p', '', esc(item[1])));
      var actions = el('div', 'repair-actions');
      item[2].forEach(function (action) {
        var button = el('button', 'btn-ghost', esc(action[0]));
        button.addEventListener('click', function () { bridge.settings.action(action[1]); });
        actions.appendChild(button);
      });
      if (actions.childElementCount) card.appendChild(actions);
      box.appendChild(card);
      cards.push({ card: card, chapter: chapter, keywords: [origin, aliases, item[0], item[1]].join(' ') });
    }
    var used = new Set([4]); // 首次加载问题已并入原编号 12
    window.towerTroubleshooting.forEach(function (row, index) {
      var item = typeof row[2] === 'number' ? cases[row[2]] : [row[2], row[3], fixes[row[6]]];
      if (typeof row[2] === 'number') used.add(row[2]);
      add(item, index < 10 ? 1 : 2, row[0], row[1]);
    });
    cases.forEach(function (item, index) { if (!used.has(index)) add(item, 3); });
    var empty = el('p', 'repair-empty', '没有匹配的问题，请尝试文件名或较短的关键词。');
    box.appendChild(empty);
    function normalize(text) { return text.toLowerCase().replace(/\s+/g, ''); }
    function filter() {
      var term = normalize(search.value).replace(/^#/, '');
      var byId = /^\d{2}$/.test(term) && cards.some(function (entry) { return entry.card.dataset.origin === term; });
      var counts = [0,0,0,0];
      cards.forEach(function (entry) {
        var hit = !term || (byId ? entry.card.dataset.origin === term :
          normalize(entry.keywords + ' ' + entry.card.textContent).includes(term));
        if (hit) { counts[0]++; counts[entry.chapter]++; }
        entry.card.hidden = !hit || (group !== 0 && group !== entry.chapter);
      });
      empty.hidden = counts[group] > 0;
      Array.from(filters.children).forEach(function (button,i) {
        button.setAttribute('aria-pressed', String(group === i));
        button.lastChild.textContent = counts[i];
      });
    }
    ['全部','学习版相关','其他问题','专项修复'].forEach(function (label,i) {
      var button = el('button', '', label + '<small></small>');
      button.onclick = function () { group = i; filter(); };
      filters.appendChild(button);
    });
    search.oninput = function () { group = 0; filter(); };
    filter();
    var link = el('a', 'repair-feedback', '在 GitHub 上提 Issue ↗');
    link.href = 'https://github.com/tamikip/erdtree-tower/issues';
    box.appendChild(link);
    return box;
  }

  function openSettings(tab) {
    setTab = typeof tab === 'string' ? tab : null;
    dropModal();
    var mask = el('div', 'modal-mask');
    mask.id = 'modalMask';
    var dlg = el('div', 'set-dialog sky-page');
    dlg.id = 'setDialog';
    mask.appendChild(dlg);
    mask.addEventListener('click', function (e) {
      if (e.target === mask) closeModal();
      document.querySelectorAll('.sel.open').forEach(function (s) {
        if (!s.contains(e.target)) s.classList.remove('open');
      });
    });
    document.getElementById('app').appendChild(mask);
    applySettingsBackdrop();
    renderSettings();
    bridge.game.queryStatus(state.game);
  }

  /* ================= 下载 / 更新 =================
     状态机：
       idle ──点按钮──► downloading ⇄ paused ──100%──► verifying ──► extracting
            ──► installing ──► finished(installed)
     页面负责 UI；真正干活交给宿主（bridge.game.download / pause / resume / cancel）。
     没有宿主时用定时器自己模拟进度，方便先看效果。
     宿主可用 onMessage 回推 { type:'game', action:'progress' } 覆盖模拟值。
     ============================================== */
  var tasks = {};          /* gameKey -> task */
  var taskTimer = null;
  var simulate = true;     /* 宿主回 {type:'app',action:'hostTakeover',payload:{download:true}} 可关掉 */

  var PHASE_TEXT = {
    queued: '排队中',
    downloading: '下载中',
    paused: '已暂停',
    ready: '待安装',
    verifying: '校验中',
    extracting: '解压中',
    installing: '安装中',
    finished: '已完成',
    failed: '下载失败',
  };

  function gb(n) {
    var u = ['B', 'KB', 'MB', 'GB', 'TB'];
    var i = 0;
    while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
    return (i >= 3 ? n.toFixed(1) : Math.round(n)) + ' ' + u[i];
  }

  function mbps(b) { return (b / 1048576).toFixed(1) + ' MB/s'; }

  function mmss(sec) {
    if (!isFinite(sec) || sec <= 0) return '--:--';
    sec = Math.round(sec);
    var m = Math.floor(sec / 60);
    var s = sec % 60;
    if (m < 60) return m + ' 分 ' + (s < 10 ? '0' : '') + s + ' 秒';
    return Math.floor(m / 60) + ' 小时 ' + (m % 60) + ' 分';
  }

  function gameSize(key) {
    var g = gameOf(key) || {};
    return (g.size || 8) * 1073741824;
  }

  /* 官方该状态不需要额外标题叠层时用它清空视频 */
  function setVideo(src) {
    var v = document.getElementById('bgVideo');
    if (!v) return;
    if (src) {
      if (v.getAttribute('data-src') !== src) {
        v.setAttribute('data-src', src);
        v.src = src;
      }
      v.classList.remove('off');
      var pr = v.play();
      if (pr && pr.catch) pr.catch(function () { /* 自动播放被拦，静默 */ });
    } else {
      v.pause();
      v.classList.add('off');
    }
  }

  /* 主按钮下面那行的内容，随安装/更新状态变 */
  function subRowFor(key) {
    var g = gameOf(key) || {};
    if (g.installed) {
      if (g.updateTo) {
        return '<button type="button" class="btn-update" data-act="update"><span>更新到</span> <span translate="no">' + esc(versionText(g.updateTo)) + '</span></button>';
      }
      return '';
    }
    /* 模组装在启动器所在文件夹，没有「定位已有安装」这一说，只显示配置里的提示 */
    return esc((g.cta && g.cta.hint) || '');
  }

  function taskStart(key, kind, opts) {
    opts = opts || {};
    var total = gameSize(key);
    if (kind === 'update') {
      total = ((gameOf(key) || {}).patchSize || 1.2) * 1073741824;
    }
    /* 模拟速度按容量自适应，让演示大约 30 秒跑完（真实实现里这个值由宿主持有） */
    var base = total / 30;
    /* 并发上限：设置里的「同时下载任务数」真的会生效 */
    var queued = runningCount() >= runtime.maxTask;
    tasks[key] = {
      key: key,
      kind: kind || 'install',
      phase: queued ? 'queued' : 'downloading',
      pre: !!opts.pre,            /* 预下载：下完不自动安装 */
      total: total,
      done: 0,
      percent: 0,
      base: base,
      speed: base * (0.8 + Math.random() * 0.4),
      paused: false,
      enter: true,
      startedAt: Date.now(),
    };
    if (queued) toast(T('task.queued', '已加入队列，等前面的下载完成'), 'info');
    bridge.game.download(key);
    ensureTimer();
    taskRender();
  }

  function taskPause(key) {
    var t = tasks[key];
    if (!t) return;
    t.paused = true;
    t.phase = 'paused';
    bridge.game.pause(key);
    taskRender();
  }

  function taskResume(key) {
    var t = tasks[key];
    if (!t) return;
    t.paused = false;
    t.phase = 'downloading';
    bridge.game.resume(key);
    taskRender();
  }

  function taskCancel(key) {
    delete tasks[key];
    bridge.game.cancel(key);
    if (taskTimer) { clearInterval(taskTimer); taskTimer = null; }
    taskRender();
  }

  /* ---- 失败与重试 ----
     真实下载必然遇到断网/校验失败，这里给出完整的失败态 + 重试。
     模拟里不会随机失败（免得演示时莫名报错），
     宿主回 { type:'game', action:'progress', payload:{ phase:'failed', error:'…' } }
     或用 hoyoApp.taskFail(key, '原因') 都能进入这个状态。 */
  function taskFail(key, reason) {
    var t = tasks[key];
    if (!t) return;
    t.phase = 'failed';
    t.error = reason || '网络中断';
    toast((gameOf(key) || {}).name || key, 'error');
    bridge.game.flush(key);
    taskRender();
  }

  function taskRetry(key) {
    var t = tasks[key];
    if (!t) return;
    /* 保留已下载的部分（真实实现里从这里续传） */
    t.phase = 'downloading';
    t.error = null;
    t.paused = false;
    t.percent = Math.min(t.percent, 100);
    t.done = t.percent / 100 * t.total;
    /* 宿主接管时按续传恢复（保留校验修复或回退历史版本的上下文，已下好的数据会跳过） */
    if (!simulate) bridge.game.resume(key);
    ensureTimer();
    taskRender();
  }

  /* ---- 预下载：先下好，等用户点安装 ---- */
  function taskPreDownload(key) {
    taskStart(key, (gameOf(key) || {}).updateTo ? 'update' : 'install', { pre: true });
    toast(T('task.preStarted', '已加入预下载，完成后可手动安装'), 'info');
  }

  /* 预下载完成但还没安装时，把按钮切成「安装」 */
  function taskInstallNow(key) {
    var t = tasks[key];
    if (!t) return;
    t.phase = 'installing';
    t.phaseLeft = 1.4;
    bridge.game.install(key);
    ensureTimer();
    taskRender();
  }

  /* 正在下载的任务数（用于并发上限） */
  function runningCount() {
    return Object.keys(tasks).filter(function (k) {
      var t = tasks[k];
      return t.phase === 'downloading' && !t.paused;
    }).length;
  }

  /* 下载/安装完成：标记已安装、清掉侧栏图标上的进度，稍后移除任务卡片 */
  function taskFinish(k) {
    var t = tasks[k];
    if (!t) return;
    t.phase = 'finished';
    t.percent = 100;
    var g = gameOf(k);
    if (g) { g.installed = true; g.updateTo = null; }
    var icon = document.querySelector('.game-icon[data-side="' + k + '"]');
    if (icon) {
      var ov = icon.querySelector('.game-icon__overlay');
      if (ov) { ov.classList.remove('visible'); ov.innerHTML = ''; }
      var bd = icon.querySelector('.game-icon__badge');
      if (bd) bd.remove();
    }
    setTimeout(function () { delete tasks[k]; taskRender(); }, 900);
    taskRender();
  }

  function ensureTimer() {
    if (taskTimer) return;
    var last = Date.now();
    taskTimer = setInterval(function () {
      var now = Date.now();
      var dt = (now - last) / 1000;
      last = now;
      var dirty = false;

      Object.keys(tasks).forEach(function (k) {
        var t = tasks[k];
        if (t.enter) t.enter = false;

        /* 排队中的任务：有空位就开跑 */
        if (t.phase === 'queued') {
          if (runningCount() < runtime.maxTask) { t.phase = 'downloading'; dirty = true; }
        }

        if (t.phase === 'downloading' && simulate && !t.paused) {
          /* 速度围绕基准抖动，模拟真实网络 */
          var bs = t.base || (t.total / 30);
          t.speed = Math.max(bs * 0.35, Math.min(bs * 1.6,
            t.speed + (Math.random() - 0.48) * bs * 0.3));
          /* 限速：设置里填了 MB/s 就真的压下来（并发时按任务数分摊） */
          var lim = runtime.limitSpeed;
          if (lim > 0) {
            var share = lim * 1048576 / Math.max(1, runningCount());
            t.speed = Math.min(t.speed, share);
          }
          t.done = Math.min(t.total, t.done + t.speed * dt);
          t.percent = t.done / t.total * 100;
          if (t.percent >= 100) {
            t.percent = 100;
            if (t.pre) {
              /* 预下载：下完停在「待安装」，等用户点 */
              t.phase = 'ready';
              toast((gameOf(k) || {}).name + ' ' +
                T('task.preDone', '预下载完成，可以安装了'), 'success');
            } else {
              t.phase = 'verifying';
              t.phaseLeft = 1.2;
            }
          }
          dirty = true;

        } else if (simulate && (t.phase === 'verifying' || t.phase === 'extracting' ||
                   t.phase === 'installing')) {
          /* 宿主接管时阶段由宿主推送（finished 走 taskFinish），这里只给模拟用 */
          t.phaseLeft -= dt;
          dirty = true;
          if (t.phaseLeft <= 0) {
            if (t.phase === 'verifying') { t.phase = 'extracting'; t.phaseLeft = 1.8; }
            else if (t.phase === 'extracting') { t.phase = 'installing'; t.phaseLeft = 1.4; }
            else taskFinish(k);
          }
        }
      });

      if (dirty) taskRender();
      if (!Object.keys(tasks).length && taskTimer) {
        clearInterval(taskTimer);
        taskTimer = null;
      }
    }, 250);
  }

  function ringSvg() {
    var C = 2 * Math.PI * 13.2;
    return '<svg viewBox="0 0 32 32">' +
      '<circle class="track" cx="16" cy="16" r="13.2"/>' +
      '<circle class="bar" cx="16" cy="16" r="13.2" ' +
      'stroke-dasharray="' + C.toFixed(2) + '" stroke-dashoffset="' + C.toFixed(2) + '"/>' +
      '</svg><span class="pct">0%</span><span class="ico"></span>';
  }

  function fillTask(node, k, t) {
    var nm = ((gameOf(k) || {}).name || k);
    if (t.phase === 'failed') {
      node.innerHTML =
        '<span class="msg">' + esc(nm) + ' · ' + esc(t.error || '下载失败') + '</span>' +
        '<button class="mini retry" data-tip="重试">' +
        '<svg viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.6" fill="none" ' +
        'stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg></button>' +
        '<button class="mini cancel" data-tip="移除">' + CONTROL_SVG.close + '</button>';
      node.querySelector('.retry').addEventListener('click', function () { taskRetry(k); });
    } else {
      var head = t.kind === 'update' ? T('task.updating', '正在更新 ') : T('task.downloading', '正在下载 ');
      node.innerHTML =
        '<span class="name">' + esc(head + nm) + '</span>' +
        '<span class="pct"></span>' +
        '<button class="mini pp" data-tip="' + (t.paused ? '继续' : '暂停') + '">' +
        (t.paused
          ? '<svg viewBox="0 0 16 16"><path d="M4 2.5l10 5.5-10 5.5z"/></svg>'
          : '<svg viewBox="0 0 16 16"><rect x="3" y="2.5" width="4" height="11" rx="1"/>' +
            '<rect x="9" y="2.5" width="4" height="11" rx="1"/></svg>') +
        '</button>' +
        '<button class="mini cancel" data-tip="取消">' + CONTROL_SVG.close + '</button>' +
        '<i class="bar-mini"></i>';
      node.querySelector('.pp').addEventListener('click', function () {
        if ((tasks[k] || {}).paused) taskResume(k); else taskPause(k);
      });
    }
    node.querySelector('.cancel').addEventListener('click', function () { taskCancel(k); });
  }

  function taskRender() {
    var keys = Object.keys(tasks);
    var active = keys.length ? tasks[keys[0]] : null;
    var btn = document.querySelector('.btn-primary');

    if (btn) {
      var key = btn.getAttribute('data-game');
      var t = tasks[key];
      var on = !!t && t.phase !== 'finished';
      btn.classList.toggle('is-busy', on);
      btn.classList.toggle('is-paused', !!t && t.paused);
      btn.classList.toggle('entering', !!t && t.enter);

      var ring = btn.querySelector('.ring');
      var label = btn.querySelector('.label');

      if (on && ring) {
        var pct = Math.round(t.percent);
        ring.querySelector('.pct').textContent = pct + '%';
        ring.classList.toggle('hundred', pct >= 100);
        var C = 2 * Math.PI * 13.2;
        ring.querySelector('.bar')
          .setAttribute('stroke-dashoffset', (C * (1 - t.percent / 100)).toFixed(2));
        ring.classList.toggle('blink', t.phase === 'downloading' && !t.paused);
        ring.querySelector('.ico').innerHTML = t.paused
          ? '<svg viewBox="0 0 16 16"><path d="M4 2.5l10 5.5-10 5.5z"/></svg>'
          : '<svg viewBox="0 0 16 16"><rect x="3" y="2.5" width="4" height="11" rx="1"/>' +
            '<rect x="9" y="2.5" width="4" height="11" rx="1"/></svg>';
        /* 失败 / 待安装 / 排队时圆环没意义，换成对应图形 */
        if (t.phase === 'failed') {
          ring.querySelector('.bar').setAttribute('stroke-dashoffset', C.toFixed(2));
          ring.querySelector('.ico').innerHTML =
            '<svg viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.6" fill="none" ' +
            'stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>' +
            '<path d="M13 3.2v3h-3" fill="none" stroke="currentColor" stroke-width="1.8" ' +
            'stroke-linecap="round" stroke-linejoin="round"/></svg>';
          ring.style.opacity = '1';
        } else if (t.phase === 'ready') {
          ring.querySelector('.ico').innerHTML =
            '<svg viewBox="0 0 16 16"><path d="M8 2v7M5 6.2 8 9.2l3-3" fill="none" ' +
            'stroke="currentColor" stroke-width="1.7" stroke-linecap="round" ' +
            'stroke-linejoin="round"/><path d="M3 12.4h10" stroke="currentColor" ' +
            'stroke-width="1.7" stroke-linecap="round"/></svg>';
        }
        if (label) {
          label.textContent =
            t.phase === 'failed' ? T('task.retry', '重试')
              : t.phase === 'ready' ? T('task.install', '安装')
                : t.paused ? T('task.paused', '已暂停')
                  : t.phase === 'queued' ? T('task.queuedShort', '排队中')
                    : t.phase === 'downloading'
                      ? (t.kind === 'update' ? T('task.updating', '更新中')
                        : T('task.downloading', '下载中'))
                      : (T('phase.' + t.phase, PHASE_TEXT[t.phase]) || '处理中');
        }
        btn.classList.toggle('is-failed', t.phase === 'failed');
      } else if (label) {
        var g = gameOf(key) || {};
        var inst = !!g.installed;
        /* 文案按安装状态取：cta.text 是未安装时的（获取/下载），
           cta.launchText 是装好后的（开始游戏） */
        label.textContent = inst
          ? ((g.cta && g.cta.launchText) || '开始游戏')
          : ((g.cta && g.cta.text) || '获取游戏');
        btn.setAttribute('data-action', inst ? 'launch' : 'download');
        var disc = btn.querySelector('.disc');
        if (disc) disc.innerHTML = inst ? CONTROL_PLAY_SVG : '<i class="arrow"></i>';
        btn.classList.remove('is-busy', 'is-paused', 'is-failed', 'entering');
        if (ring) ring.style.opacity = '';
      }
    }

    /* 副行：下载中显示 容量、速度、剩余时间；没任务时还原成定位链接 */
    var ctaSub = document.querySelector('.cta-sub');
    var ckey = btn && btn.getAttribute('data-game');
    var tk = ckey ? tasks[ckey] : null;
    if (ctaSub) {
      if (tk && tk.phase === 'downloading') {
        var left = tk.speed > 0 ? (tk.total - tk.done) / tk.speed : 0;
        ctaSub.removeAttribute('data-shown');
        ctaSub.innerHTML =
          '<span>' + gb(tk.done) + ' / ' + gb(tk.total) + '</span>' +
          '<span>' + mbps(tk.speed) + '</span>' +
          (left ? '<span>剩余 ' + mmss(left) + '</span>' : '');
      } else {
        /* 任务结束/取消后要把下载读数清掉，否则会一直挂着上一次的速度 */
        /* 暂停、失败时主按钮自己就是「继续 / 重试」，不再挂一个「更新到」 */
        var want = !tk ? subRowFor(ckey)
          : tk.phase === 'paused' ? '<span>' + gb(tk.done) + ' / ' + gb(tk.total) + '</span>' : '';
        /* 和上次写入的比，不和页面上的比：页面上的可能已经翻译过，会被误当成变了而重播入场 */
        if (ctaSub.getAttribute('data-shown') !== want) {
          ctaSub.setAttribute('data-shown', want);
          ctaSub.innerHTML = want;
        }
      }
    }

    /* 任务列表：一条任务一个卡片，支持并发。失败态带重试。
       卡片留着重复用，进度只改数字和进度条；重建的话入场动画会重播，按到一半的按钮也会丢点击。 */
    var box = document.getElementById('tasks');
    if (box) {
      Array.prototype.slice.call(box.children).forEach(function (node) {
        if (tasks[node.getAttribute('data-task')]) return;
        leave(node, function () {
          node.remove();
          box.classList.toggle('hide', !box.children.length);
        });
      });
      keys.forEach(function (k) {
        var t = tasks[k];
        var node = box.querySelector('.task[data-task="' + k + '"]:not(.leaving)');
        if (!node) {
          node = el('div', 'task');
          node.setAttribute('data-task', k);
          box.appendChild(node);
          box.classList.remove('hide');
        }
        var failed = t.phase === 'failed';
        var look = failed ? 'failed ' + (t.error || '') : t.kind + (t.paused ? ' paused' : ' running');
        if (node.getAttribute('data-look') !== look) {
          node.setAttribute('data-look', look);
          node.classList.toggle('failed', failed);
          fillTask(node, k, t);
        }
        if (!failed) {
          node.querySelector('.pct').textContent = Math.round(t.percent) + '%';
          node.querySelector('.bar-mini').style.width = t.percent.toFixed(1) + '%';
        }
      });
    }

    /* 侧栏图标：蒙层 + 百分比 + 角标 */
    keys.forEach(function (k) {
      var t = tasks[k];
      var icon = document.querySelector('.game-icon[data-side="' + k + '"]');
      if (!icon) return;
      var ov = icon.querySelector('.game-icon__overlay');
      if (ov) {
        ov.classList.add('visible');
        ov.innerHTML = '<span class="pct">' + Math.round(t.percent) + '%</span>';
      }
      if (!icon.querySelector('.game-icon__badge')) {
        var bd = document.createElement('i');
        bd.className = 'game-icon__badge';
        bd.innerHTML = '<svg viewBox="0 0 12 12"><path d="M6 1.5v6.5M3.2 5.4 6 8.2l2.8-2.8" ' +
          'fill="none" stroke="#16171a" stroke-width="1.7" stroke-linecap="round" ' +
          'stroke-linejoin="round"/></svg>';
        icon.appendChild(bd);
      }
    });

    /* 底部进度文字 */
    var prog = document.querySelector('.progress');
    if (prog && active) {
      prog.innerHTML = (active.kind === 'update' ? '正在更新 ' : '正在下载 ') +
        '<b>' + Math.round(active.percent) + '%</b>';
    }
  }

  /* ---- 检查更新 ---- */
  function checkUpdates() {
    setState.updateStatus = '正在检查…';
    renderSettings();
    /* 有宿主时按钮已经发了 settings.action，结果由宿主回推 updateResult；浏览器预览才模拟 */
    if (bridge.isWebView2) return;
    setTimeout(function () {
      var any = null;
      Object.keys(CFG.games || {}).forEach(function (k) {
        if (CFG.games[k] && CFG.games[k].updateTo) any = k;
      });
      if (any) {
        setState.updateStatus = '发现新版本 ' + (gameOf(any).updateTo || '');
      } else {
        setState.updateStatus = '已是最新版本';
      }
      renderSettings();
    }, 1600);
  }

  /* ================= 区服切换（官方 .hyp-server-switcher）================= */
  function renderServerSwitcher(game) {
    var list = (game && game.servers) || [];
    var old = document.getElementById('srvHost');
    if (old) old.remove();
    if (!list.length) return;
    var host = el('div', 'srv-host');
    host.id = 'srvHost';
    var sw = el('div', 'srv-switch');
    var btn = el('button', 'srv-btn');
    var cur = list[Math.min(state.server, list.length - 1)];
    btn.innerHTML = '<span>' + esc(cur.name || cur.key || '') + '</span>';
    sw.appendChild(btn);
    host.appendChild(sw);
    document.getElementById('view').appendChild(host);

    btn.addEventListener('click', function (e) {
      e.stopPropagation();
      var html = '<div class="pop-sep"></div>' + list.map(function (s, i) {
        return '<button class="pop-item' + (i === state.server ? ' on' : '') +
          '" data-i="' + i + '">' + esc(s.name || s.key) +
          (s.tag ? ' <span class="uid">' + esc(s.tag) + '</span>' : '') + '</button>';
      }).join('');
      var pop = UI.openPopup(sw, html, { align: 'left', cls: 'srv-pop' });
      pop.addEventListener('click', function (ev) {
        var it = ev.target.closest('[data-i]');
        if (!it) return;
        state.server = +it.getAttribute('data-i');
        UI.closePopup();
        renderServerSwitcher(game);
        bridge.game.select(state.game);
        toast(T('server.switched', '已切换到 ') + (list[state.server].name || ''), 'success');
      });
    });
  }

  /* ================= 账号弹窗（官方 #hyp-account-popup）================= */
  function openAccountPopup(anchor) {
    var A = (CFG.account) || {};
    var html =
      '<div class="pop-head">' +
      '<img src="' + esc(A.avatar || 'assets/icons/logo-app.svg') + '" alt="">' +
      '<div><div class="nick">' + esc(A.nick || T('account.guest', '未登录')) + '</div>' +
      '<div class="uid">' + esc(A.uid || '—') + '</div></div></div>' +
      '<button class="pop-item" data-a="switch">' + esc(T('account.switch', '切换账号')) + '</button>' +
      '<button class="pop-item" data-a="logout">' + esc(T('account.logout', '退出登录')) + '</button>' +
      '<div class="pop-sep"></div>' +
      '<button class="pop-item" data-a="settings">' + esc(T('account.settings', '设置')) + '</button>' +
      '<button class="pop-item danger" data-a="quit">' + esc(T('account.quit', '退出启动器')) + '</button>';
    var pop = UI.openPopup(anchor, html, { align: 'left', cls: 'acct-pop' });
    pop.addEventListener('click', function (e) {
      var it = e.target.closest('[data-a]');
      if (!it) return;
      var a = it.getAttribute('data-a');
      UI.closePopup();
      if (a === 'settings') { openSettings(); return; }
      if (a === 'quit') { bridge.app.quit(); toast(T('account.quitSent', '已请求退出（需宿主接管）'), 'info'); return; }
      if (a === 'switch') { toast(T('account.switchSent', '请在宿主里完成账号切换'), 'info'); return; }
      if (a === 'logout') { toast(T('account.logoutSent', '已请求退出登录'), 'info'); return; }
    });
  }

  /* ================= 游戏右键菜单：启动 / 定位 / 校验 / 卸载 ================= */
  function openGameMenu(anchor, key) {
    var g = gameOf(key) || {};
    var html =
      '<div class="pop-head"><img src="' + esc(g.icon || '') + '" alt="">' +
      '<div><div class="nick">' + esc(g.name || key) + '</div>' +
      '<div class="uid">整合包 ' + esc(g.version || '—') + '</div></div></div>';
    if (g.installed) {
      html += '<button class="pop-item" data-a="launch">' + esc(T('menu.launch', '启动游戏')) + '</button>' + (g.updateTo ? '<button class="pop-item" data-a="download">立即更新</button>' : '') +
        '<button class="pop-item" data-a="locate">' + esc(T('menu.locate', '打开安装目录')) + '</button>' +
        '<button class="pop-item" data-a="verify">' + esc(T('menu.verify', '校验文件完整性')) + '</button>';
    } else {
      html += '<button class="pop-item" data-a="download">' + esc(T('menu.download', '下载')) + '</button>';
    }
    var pop = UI.openPopup(anchor, html, { align: 'left', cls: 'game-pop' });
    pop.addEventListener('click', function (e) {
      var it = e.target.closest('[data-a]');
      if (!it) return;
      var a = it.getAttribute('data-a');
      UI.closePopup();
      if (a === 'launch') { bridge.game.launch(key); toast(T('menu.launched', '已请求启动'), 'success'); }
      else if (a === 'locate') bridge.game.locate(key);
      else if (a === 'verify') { toast(T('menu.verifying', '开始校验文件…'), 'info'); bridge.settings.action('verify'); }
      else if (a === 'download') taskStart(key, g.updateTo ? 'update' : 'install');
    });
  }

  /* ================= Hub 骨架屏 =================
     官方用 .hyp-el-skeleton；这里首屏先出骨架，避免卡片图未加载时闪一下。
     ============================================ */
  function hubSkeletonHtml() {
    var n = ((CFG.hub && CFG.hub.entries) || []).length || 3;
    var out = '<div class="hub-row hub-sk">';
    for (var i = 0; i < n; i++) {
      out += '<div class="hub-item"><div class="sk sk-card"><i></i></div></div>';
    }
    return out + '</div>';
  }

  function init() {
    /* 舞台模式：视口大于 1280x720 时把画布居中（浏览器 kiosk 预览无边框观感用） */
    if (/[?&]stage=1\b/.test(location.search)) {
      document.documentElement.classList.add('stage');
    }

    /* ---- 宿主 -> 页面 ----
       宿主可以用这些消息驱动界面，页面就不再自己模拟：
         { type:'game', action:'progress',    payload:{ game, percent, speed, phase, kind } }
         { type:'game', action:'status',      payload:{ game, installed, version, updateTo } }
         { type:'app',  action:'hostTakeover',payload:{ download:true } }   // 关掉模拟
         { type:'app',  action:'updateResult',payload:{ latest:true, version } }
         { type:'app',  action:'toast',       payload:{ text, kind, ms, button, then } }
         { type:'settings', action:'values',  payload:{ key: value, ... } }
         { type:'game', action:'news',        payload:{ game, tab, items:[{ title, date, href }] } }
       progress 的 phase 为 finished / failed（附 error）时直接收尾。
    ---- */
    bridge.onMessage(function (msg) {
      if (!msg || typeof msg !== 'object') return;
      var p = msg.payload || {};
      if (msg.type === 'game' && msg.action === 'launchProgress' && p.game) {
        setLaunchProgress(p); return;
      }

      if (msg.type === 'app' && msg.action === 'releaseHistory') {
        showReleaseHistory(p);
        return;
      }

      if (msg.type === 'app' && msg.action === 'hostTakeover') {
        if (p.download != null) simulate = !p.download;
        return;
      }

      if (msg.type === 'game' && msg.action === 'progress' && p.game) {
        if (p.phase === 'cancelled') {
          delete tasks[p.game];
          taskRender();
          return;
        }
        var t = tasks[p.game];
        if (!t) {
          t = tasks[p.game] = {
            key: p.game, kind: p.kind || 'install', phase: 'downloading',
            total: gameSize(p.game), done: 0, percent: 0, speed: 0, paused: false,
          };
          ensureTimer();
        }
        if (p.total) t.total = p.total;
        if (p.percent != null) {
          t.percent = Math.max(0, Math.min(100, p.percent));
          t.done = t.percent / 100 * t.total;
        }
        if (p.speed != null) t.speed = p.speed;
        if (p.paused != null) t.paused = !!p.paused;
        if (p.phase === 'finished') { taskFinish(p.game); return; }
        if (p.phase === 'failed') { taskFail(p.game, p.error); return; }
        if (p.phase) t.phase = p.phase;
        if (t.percent >= 100 && t.phase === 'downloading') t.phase = 'verifying';
        taskRender();
        return;
      }

      if (msg.type === 'expansion' && msg.action === 'state') {
        packs = p;
        var trigger = document.getElementById('expansionTrigger');
        if (trigger) {
          trigger.classList.toggle('pack-active', !!p.active);
          var packEnglish = document.documentElement.lang === 'en-US';
          var activeName = p.active && packName(p.active,packEnglish);
          trigger.setAttribute('data-tip', activeName || '拓展包');
          trigger.querySelector('.social-cap').textContent = p.active && p.active.indexOf('-') !== -1 ?
            (packEnglish ? 'Packs ' : '组合 ') + p.active.split('-').length :
            (p.active ? ({erte:packEnglish ? 'DS3' : activeName,convergence:'法魂',shs:'剑心'})[p.active] || activeName : '拓展包');
        }
        var packEl = document.getElementById('packList');
        if (packEl && packEl.parentNode) renderPackList(packEl.parentNode);
        if (document.getElementById('lobbyDialog') && lobbyState.activePack !== (p.active || '')) {
          lobbyState.activePack = p.active || '';
          lobbyState.hostConfirmed = false;
          lobbyState.confirmRoom = null;
          lobbyState.confirmChecked = false;
          renderLobby();
        }
        return;
      }
      if (msg.type === 'workshop' && msg.action === 'state') {
        workshopState.fresh = workshopState.loading && !p.loading;
        workshopState.loading = !!p.loading;
        workshopState.error = p.error || '';
        workshopState.busyRepo = p.busyRepo || '';
        if (p.topic) workshopState.topic = p.topic;
        if (Array.isArray(p.mods)) workshopState.mods = p.mods;
        renderWorkshop();
        return;
      }
      if (msg.type === 'lobby' && (msg.action === 'busy' || msg.action === 'idle')) {
        lobbyState.busy = msg.action === 'busy'; renderLobby(); return;
      }
      if (msg.type === 'lobby' && msg.action === 'launching') {
        if (document.getElementById('lobbyDialog')) closeModal();
        return;
      }
      if (msg.type === 'lobby' && msg.action === 'confirm' && p.room) {
        lobbyState.busy = false;
        lobbyState.loading = false;
        lobbyState.error = '';
        if (p.version) lobbyState.version = p.version;
        if (typeof p.activePack === 'string') lobbyState.activePack = p.activePack;
        var existingIdx = lobbyState.rooms.findIndex(function (r) { return r.id === p.room.id; });
        if (existingIdx >= 0) lobbyState.rooms[existingIdx] = p.room;
        else lobbyState.rooms.unshift(p.room);
        lobbyState.confirmRoom = p.room;
        lobbyState.confirmChecked = false;
        lobbyState.confirmPass = '';
        renderLobby();
        return;
      }
      if (msg.type === 'lobby' && msg.action === 'resolved' && p.room) {
        lobbyState.rooms = [p.room]; lobbyState.joining = null; lobbyState.view = 'list'; lobbyState.remoteQuery = p.room.name || '';
        lobbyState.version = p.version || ''; lobbyState.query = ''; lobbyState.page = 0; lobbyState.error = ''; lobbyState.loading = false;
        lobbyState.confirmRoom = p.room; lobbyState.confirmChecked = false; lobbyState.confirmPass = '';
        renderLobby(); return;
      }
      /* 联机大厅的房间列表（或查询失败的原因） */
      if (msg.type === 'lobby' && msg.action === 'rooms') {
        lobbyState.loading = false;
        lobbyState.error = p.error || '';
        lobbyState.rooms = sortRooms(p.rooms || []);
        lobbyState.fresh = true;
        lobbyState.limited = !!p.limited;
        lobbyState.page = 0;
        if (p.version) lobbyState.version = p.version;
        if (typeof p.activePack === 'string') lobbyState.activePack = p.activePack;
        lobbyState.mine = p.mine || null;
        if (lobbyState.confirmRoom && !lobbyState.rooms.some(function (r) { return r.id === lobbyState.confirmRoom.id; })) {
          lobbyState.confirmRoom = null; lobbyState.confirmChecked = false;
        }
        renderLobby();
        return;
      }

      /* 宿主推送设置页的值（启动模式、游戏目录、当前版本、更新状态等），宿主是这些值的来源 */
      if (msg.type === 'settings' && msg.action === 'values') {
        var prevPlugins = setState.plugins;
        Object.keys(p).forEach(function (k) { setState[k] = p[k]; });
        var needRebuild = false;
        if (p.launcherLanguage || p.language) {
          var languageValues = {};
          if (p.launcherLanguage) languageValues.launcherLanguage = p.launcherLanguage;
          if (p.language) languageValues.language = p.language;
          saveStore(languageValues);
          window.launcherLanguage.apply(setState.launcherLanguage, setState.language);
          needRebuild = true;
        }
        var dlg = document.getElementById('setDialog');
        if (dlg) {
          if (!needRebuild && 'gameDir' in p) needRebuild = true;
          if (!needRebuild && setTab === 'about' && ('version' in p || 'launcherVersion' in p)) needRebuild = true;
          if (!needRebuild && 'plugins' in p && setTab === 'plugins') {
            var oldList = Array.isArray(prevPlugins) ? prevPlugins : [];
            var newList = Array.isArray(p.plugins) ? p.plugins : [];
            var samePlugins = oldList.length === newList.length && newList.length > 0 && oldList.every(function (op, idx) {
              var np = newList[idx];
              return op && np && op.path === np.path && op.name === np.name && op.version === np.version && !!op.exists === !!np.exists;
            });
            var existingPluginRows = dlg.querySelectorAll('.plugin-row[data-plugin-path]');
            if (samePlugins && existingPluginRows.length === newList.length) {
              newList.forEach(function (pl, idx) {
                var sw = existingPluginRows[idx].querySelector('.sw');
                if (sw) {
                  sw.classList.toggle('on', !!pl.enabled);
                  sw.setAttribute('aria-checked', pl.enabled ? 'true' : 'false');
                }
              });
            } else {
              needRebuild = true;
            }
          }
          if (needRebuild) {
            renderSettings();
          } else {
            var rows = dlg.querySelectorAll('.set-row[data-key]');
            for (var ri = 0; ri < rows.length; ri++) {
              var row = rows[ri];
              var rk = row.getAttribute('data-key');
              if (!(rk in p)) continue;
              var rv = p[rk];
              var swEl = row.querySelector('.sw');
              if (swEl) {
                swEl.classList.toggle('on', !!rv);
                swEl.setAttribute('aria-checked', rv ? 'true' : 'false');
                continue;
              }
              var valEl = row.querySelector('.ctrl > .value');
              if (valEl) { valEl.textContent = String(rv == null ? '' : rv); continue; }
              var inpEl = row.querySelector('input.inp');
              if (inpEl && document.activeElement !== inpEl) { inpEl.value = rv == null ? '' : rv; continue; }
              var selBtn = row.querySelector('.sel-btn');
              if (selBtn) {
                selBtn.textContent = String(rv == null ? '' : rv);
                row.querySelectorAll('.sel-item').forEach(function (it) {
                  it.classList.toggle('on', it.getAttribute('data-value') === String(rv));
                });
                continue;
              }
              var segBtns = row.querySelectorAll('.seg button');
              if (segBtns.length) {
                segBtns.forEach(function (b) {
                  b.classList.toggle('on', b.getAttribute('data-value') === String(rv));
                });
              }
            }
          }
        }
        return;
      }

      /* 宿主推送问题反馈上传进度 */
      if (msg.type === 'feedback' && msg.action === 'progress') {
        var pct = (p && typeof p.percent === 'number') ? p.percent : fbProgressVal;
        setFeedbackProgress(Math.max(fbProgressVal, pct), p && p.stage, 'is-active');
        if (pct >= 40 && pct < 90) startFeedbackCreep(89);
        return;
      }

      /* 宿主返回问题反馈提交结果 */
      if (msg.type === 'feedback' && msg.action === 'result') {
        stopFeedbackCreep();
        var ov = document.getElementById('feedbackOverlay');
        if (!ov) return;
        var submitBtn = ov.querySelector('#fbSubmitBtn');
        var localBtn = ov.querySelector('#fbLocalBtn');
        var statusEl = ov.querySelector('#fbStatus');
        if (submitBtn) { submitBtn.disabled = false; submitBtn.textContent = '一键提交'; }
        if (localBtn) localBtn.disabled = false;
        if (!statusEl) return;
        var localPath = p && p.localPath ? String(p.localPath) : '';
        var openBtnHtml = localPath
          ? ' <button type="button" class="fb-inline-link" data-open-fb="1">打开文件位置</button>'
          : '';
        if (p && p.ok && p.id) {
          setFeedbackProgress(100, '提交完成', 'is-done');
          statusEl.className = 'fb-status is-ok';
          var plainNum = String(p.id).replace(/^#/, '');
          if (p.appended) {
            statusEl.innerHTML = '<span>已成功将本机日志补充到反馈 </span><strong translate="no">' + esc(p.id) + '</strong><span>（同时保留了本地备份）</span>' + openBtnHtml;
          } else {
            var copyBtnHtml = ' <button type="button" class="fb-inline-link" data-copy-coop="1">复制队友补充口令</button>';
            statusEl.innerHTML = '<span>已成功提交给作者，反馈编号：</span><strong translate="no">' + esc(p.id) + '</strong><span>（联机问题可让队友在反馈页填 </span><strong translate="no">' + esc(plainNum) + '</strong><span> 直接传日志）</span>' + copyBtnHtml + openBtnHtml;
          }
          if (submitBtn) { submitBtn.textContent = '已完成'; submitBtn.disabled = true; }
          var copyLink = statusEl.querySelector('[data-copy-coop]');
          if (copyLink) {
            copyLink.addEventListener('click', function () {
              var tip = '联机问题反馈编号 ' + p.id + '：打开爬塔启动器 → 反馈，在「补充到已有反馈编号」里填 ' + plainNum + '，不用写描述直接点「一键提交」即可把你的日志附到同一条反馈里。';
              if (navigator.clipboard && navigator.clipboard.writeText) {
                navigator.clipboard.writeText(tip).then(function () { copyLink.textContent = '已复制'; });
              }
            });
          }
        } else if (p && p.ok && p.localOnly) {
          setFeedbackProgress(100, '打包完成', 'is-done');
          statusEl.className = 'fb-status is-ok';
          statusEl.innerHTML = '<span>' + (p.unconfigured
            ? '反馈包（含问题描述、QQ 与脱敏日志）已保存到本地。在线直传接口尚未配置，请将压缩包发给作者。'
            : '反馈包（含问题描述、QQ 与脱敏日志）已保存到本地。') + '</span>' + openBtnHtml;
        } else {
          setFeedbackProgress(Math.max(fbProgressVal, 20), '提交未完成', 'is-fail');
          statusEl.className = 'fb-status is-err';
          statusEl.innerHTML = '<span>' + esc((p && p.error) || '提交失败，请重试或改为本地导出。') + '</span>' + openBtnHtml;
        }
        var openLink = statusEl.querySelector('[data-open-fb]');
        if (openLink) {
          openLink.addEventListener('click', function () {
            bridge.settings.action('openFeedbackFile', { path: localPath });
          });
        }
        return;
      }

      /* 宿主推送地图卡档扫描结果 */
      if (msg.type === 'recovery' && msg.action === 'list') {
        if (mapRecoveryTimer) { clearTimeout(mapRecoveryTimer); mapRecoveryTimer = null; }
        mapRecoveryState = {
          loading: false,
          loaded: true,
          failed: false,
          totalScanned: (p && p.totalScanned) || 0,
          items: Array.isArray(p && p.items) ? p.items : [],
        };
        var mrBox = document.getElementById('mapRecoveryBox');
        if (mrBox) renderMapRecovery(mrBox);
        return;
      }

      /* 宿主替换某个资讯分页的条目（检查更新后把最新版本的更新说明放进「公告」） */
      if (msg.type === 'game' && msg.action === 'news' && p.game && p.tab) {
        var ng = gameOf(p.game);
        if (ng) {
          ng.news = ng.news || {};
          if (typeof p.notes === 'string') {
            var id = p.game + '/' + (p.tag || p.version);
            ng.announcement = p;
            if (p.offer && ng.installed && ng.updateTo === p.version && !announced.has(id)) {
              announced.add(id);
              showAnnouncement(p);
            }
          } else {
            if (p.tab === 'notice') ng.announcement = null;
            ng.news[p.tab] = p.items || [];
          }
          if (state.route === 'launcher' && state.game === p.game) renderNews();
        }
        return;
      }

      /* 宿主的一次性提示（启动失败原因、需要重启启动器等） */
      if (msg.type === 'app' && msg.action === 'toast') {
        /* 启动失败的原因和「打开日志」已经在顶部横幅里，主页看得见时不再弹一条一样的 */
        if (p.then === 'openLogs' && document.querySelector('#launch-status.is-failed:not([hidden])') &&
            !document.querySelector(':is(.modal-mask, .fb-overlay, .wiki-overlay:not(.off)):not(.leaving)')) return;
        /* 带按钮的提示（如「立即重启」）：点按钮把 then 作为 settings.action 交回宿主 */
        if (p.button && UI) {
          UI.toast(String(p.text || ''), {
            type: p.kind || 'info', duration: p.ms == null ? 4200 : p.ms, action: String(p.button),
            onAction: function () { bridge.settings.action(p.then); },
          });
        } else {
          toast(String(p.text || ''), p.kind || 'info', p.ms == null ? 4200 : p.ms);
        }
        return;
      }

      if (msg.type === 'game' && msg.action === 'status' && p.game) {
        var g = gameOf(p.game);
        if (g) {
          if (p.installed != null) g.installed = !!p.installed;
          if (p.version) g.version = p.version;
          if (p.note != null) g.note = p.note;
          g.updateTo = p.updateTo || null;
          var announcement = document.getElementById('updateAnnouncement');
          if (announcement && g.announcement && g.updateTo !== g.announcement.version) announcement.close();
          syncLauncher(p.game);
        }
        return;
      }

      if (msg.type === 'app' && msg.action === 'updateResult') {
        setState.updateStatus = p.latest === false
          ? ('发现新版本 ' + (p.version || ''))
          : '已是最新版本';
        if (document.getElementById('setDialog')) renderSettings();
      }
    });

    renderWindowControls();
    renderSidebar();
    renderSocial();
    bridge.expansion.list();

    /* 可用性：键盘焦点圈 + 自定义 tooltip */
    initA11y();
    /* 设置持久化：启动时就要把存过的值读进 setState。
       否则「限速」「同时下载任务数」这类只在打开设置弹窗后才生效。 */
    initSetState();
    new MutationObserver(function () {
      renderNews();
      var g = gameOf(state.game);
      if (g && g.announcement && document.querySelector('#updateAnnouncement[open]')) showAnnouncement(g.announcement);
    }).observe(document.documentElement, { attributes: true, attributeFilter: ['lang'] });
    loadRuntime();
    applyLocalSettings();
    /* 视口比 1280x720 小时整体等比缩放，避免溢出 */
    fitCanvas();
    window.addEventListener('resize', fitCanvas);

    var logoLink = document.getElementById('sidebarLogo');
    if (logoLink) {
      logoLink.addEventListener('click', function (e) {
        e.preventDefault();
        /* 只有一个游戏：logo 回到主页（外壳原来是去 Hub 游戏选择页）。点空白处回 Hub 也去掉了 */
        if (gameOf(CFG.app.primaryGame)) {
          state.route = 'launcher';
          renderLauncher(CFG.app.primaryGame);
        } else {
          goHub();
        }
      });
    }

    /* 首屏：支持 ?page=hub 或 ?game=<key> 覆盖配置，便于预览与验证 */
    var q = {};
    (location.search || '').replace(/^\?/, '').split('&').forEach(function (kv) {
      if (!kv) return;
      var p = kv.split('=');
      q[decodeURIComponent(p[0])] = decodeURIComponent(p[1] || '');
    });

    var wantHub = q.page === 'hub';
    var wantGame = q.game || CFG.app.primaryGame;
    var hubIdx = -1;
    CFG.hub.entries.forEach(function (e, i) {
      if (e.key === wantGame) hubIdx = i;
    });
    if (hubIdx >= 0) state.hubIndex = hubIdx;

    if (wantHub || !wantGame || !gameOf(wantGame)) {
      state.route = 'hub';
      renderHub();
    } else {
      state.route = 'launcher';
      renderLauncher(wantGame);
    }

    /* 窗口弹出入场完成后清理标记 */
    setTimeout(function () {
      document.body.classList.remove('is-booting');
    }, 600);

  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }

  /* 供宿主或调试调用 */
  window.hoyoApp = {
    goHub: goHub,
    openGame: function (key) {
      state.route = 'launcher';
      renderLauncher(key);
    },
    openModal: openModal,
    closeModal: closeModal,
    openSettings: openSettings,
    /* 下载/更新：暴露出来便于宿主与调试（也能手动推一个假进度看效果） */
    taskStart: taskStart,
    taskPause: taskPause,
    taskResume: taskResume,
    taskCancel: taskCancel,
    taskRetry: taskRetry,
    taskFail: taskFail,
    taskPreDownload: taskPreDownload,
    taskInstallNow: taskInstallNow,
    tasks: tasks,
    setSimulate: function (v) { simulate = !!v; },
    checkUpdates: checkUpdates,
    /* 设置：读写本地存储，方便宿主/调试核对 */
    loadStore: loadStore,
    applyLocalSettings: applyLocalSettings,
    /* 通用 UI */
    ui: UI,
    state: state,
  };
})();
