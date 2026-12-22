/* ============================================================
   应用主逻辑：外壳渲染 + 路由 + 启动页/Hub页 + 交互
   ============================================================ */

(function () {
  'use strict';

  var CFG = window.HOYO_CONFIG;
  var bridge = window.hoyoBridge;
  var UI = window.hoyoUI;
  var launchStates = {};
  var steamReminder = '请先启动并登录 Steam，游戏运行期间保持 Steam 开启。若 Steam 弹出启动确认，请切换到 Steam 完成确认。';

  function renderLaunchProgress() {
    var box = document.getElementById('launch-status');
    if (!box) return;
    var p = launchStates[state.game];
    var button = document.querySelector('.cta .btn-primary');
    if (button && button.getAttribute('data-action') === 'launch') button.disabled = !!(p && p.active);
    box.hidden = !p || p.phase === 'cancelled';
    if (!p || box.hidden) return;
    var known = typeof p.percent === 'number' && isFinite(p.percent);
    var percent = known ? Math.max(0, Math.min(100, p.percent)) : null;
    var seconds = Math.max(0, Math.floor(p.elapsed || 0));
    box.className = 'launch-status' + (p.phase === 'failed' ? ' failed' : '') + (!known && p.active ? ' indeterminate' : '');
    box.innerHTML = '<div class="launch-status-head"><strong>' + esc(p.text || '正在启动') + '</strong><span>' +
      Math.floor(seconds / 60) + ':' + ('0' + seconds % 60).slice(-2) + '</span></div>' +
      (p.detail ? '<div class="launch-status-detail">' + esc(p.detail) + '</div>' : '') +
      (p.active ? '<div class="launch-status-detail" role="note">' + esc(steamReminder) + '</div>' : '') +
      '<div class="launch-status-track" role="progressbar" aria-label="当前启动阶段" aria-valuemin="0" aria-valuemax="100"' +
      (known ? ' aria-valuenow="' + Math.round(percent) + '"' : '') + '><span style="width:' +
      (known ? percent : p.active ? 32 : p.phase === 'finished' ? 100 : 0) + '%"></span></div>' +
      '<div class="launch-status-meta">' + (known ? '当前阶段已完成 ' + esc(p.done) + ' / ' + esc(p.total) + ' · ' + Math.round(percent) + '%' :
        p.active ? '正在处理 · 耗时持续更新' : p.phase === 'failed' ? '请打开启动日志查看详情' : '启动状态已更新') + '</div>';
  }

  var state = {
    route: 'launcher', // 'launcher' | 'hub'
    game: CFG.app.primaryGame || (CFG.hub.entries[0] && CFG.hub.entries[0].key),
    tab: 'activity',
    slide: 0,
    playing: true,
    hubIndex: 0, // Hub 页当前选中的卡片序号
    server: 0,   // 当前区服序号
    bgIndex: 0,  // 当前背景序号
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
    /* 爱发电：心形里一道闪电 */
    'social-afdian': '<path d="M12 20.5s-8-4.6-8-10.6A4.4 4.4 0 0 1 12 7.3a4.4 4.4 0 0 1 8 2.6c0 6-8 10.6-8 10.6Z"/><path d="m12.8 9.2-2.3 3.6h3l-2.3 3.6"/>',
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
        (item.icon === 'social-qq' || item.icon === 'social-bilibili'
          ? '<span class="social-brand-icon ' + item.icon + '" aria-hidden="true"></span>'
          : SOCIAL_ICONS[item.icon]
          ? '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + SOCIAL_ICONS[item.icon] + '</svg>'
          : '<img src="assets/icons/' + esc(item.icon) + '.png" alt="">') +
        (item.badge ? '<i class="badge"></i>' : '') +
        (item.label ? '<span class="social-flyout">' + esc(item.label) + '</span>' : '');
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

    bg.classList.add('bg-fading');
    setTimeout(function () {
      art.src = (game && game.background) || '';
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

  /* ---------------- 启动页 ---------------- */
  function renderLauncher(key) {
    var game = gameOf(key);
    if (!game) return renderHub();

    state.game = key;
    state.tab = 'notice';
    state.slide = 0;

    applyAccent(game);
    applyBackground(game, 0, game.scrim === true, game.vignette);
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

    /* 资讯面板（公告 / 特色 / 指南） */
    var TABS = [
      ['notice', '公告'],
      ['activity', '特色'],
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
    var launchBox = el('section', 'launch-status');
    launchBox.id = 'launch-status'; launchBox.hidden = true;
    page.appendChild(launchBox);

    /* --- 底部进度 --- */
    if (game.progress) {
      page.appendChild(el('div', 'progress',
        esc(game.progress.text) + ' <b>' + esc(game.progress.done) + '/' + esc(game.progress.total) + '</b>'));
    }

    /* 背景切换器挂在 #bgSwitch（在 #view 之外），随时可渲染 */
    renderBgSwitcher(game);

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
      li.innerHTML = '<span class="news-dot" aria-hidden="true"></span>' +
        '<span class="news-title">' + esc(title) + '</span>' +
        (n.date ? '<span class="news-date">' + esc(n.date) + '</span>' : '');
      li.addEventListener('click', function () {
        if (n.action === 'announcement') showAnnouncement(game.announcement);
        else if (n.action === 'openWiki') openWikiOverlay();
        else if (n.action === 'releaseHistory' || n.action === 'openGuide') bridge.settings.action(n.action);
        else if (n.action === 'troubleshoot') openSettings('troubleshoot');
        else if (n.action === 'expansions') { packDraft = null; openSettings('expansions'); bridge.expansion.list(); }
        else if (n.action === 'lobby') openLobby();
        else if (n.action === 'classDetail') {
          var slide = (game.carousel || [])[state.slide] || (game.carousel || [])[0];
          if (slide && slide.detail) openClassDetail(slide);
        }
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
  var packs = { active: '', ready: [], singles: ['erte', 'convergence', 'shs'], labels: {}, canCombineTools: false };
  function getPackOrder() {
    var list = Array.isArray(packs.singles) && packs.singles.length ? packs.singles : ['erte', 'convergence', 'shs'];
    return list;
  }
  function packSingleName(key, en) {
    var custom = packs.labels && packs.labels[key];
    if (custom) return custom;
    var names = {erte:en ? 'Dark Souls III' : '暗黑之魂3', convergence:en ? 'Convergence' : '法魂', shs:en ? 'Shura' : '剑心修罗'};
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
  var packDraft = null;
  function renderPackList(container, draft) {
    if (!container) return;
    if (typeof draft === 'string') packDraft = draft;
    var en = document.documentElement.lang === 'en-US', busy = !!packs.combining;
    var packOrder = getPackOrder();
    var selected = (busy ? packs.combining : typeof packDraft === 'string' ? packDraft : packs.active).split('-');
    var id = packOrder.filter(function (p) { return selected.indexOf(p) >= 0; }).join('-');
    var cached = !id || (packs.ready || []).indexOf(id) >= 0;
    var canBuild = canBuildCombo(id);
    var disabled = busy || id === packs.active || (!cached && !canBuild);
    var steps = en ? {copy:'Preparing files', params:'Merging parameters', icons:'Building icon atlases', motions:'Merging animations and effects', compile:'Compiling', verify:'Checking files'} :
      {copy:'准备文件', params:'合并装备和法术参数', icons:'生成图标图集', motions:'合并动作和特效', compile:'编译爬塔模块', verify:'核验奖励与存档配置'};
    steps.routing = en ? 'Checking weapon behaviors' : '核对武器攻击判定';
    var hint = busy ? ((steps[packs.packStep] || (en ? 'Building' : '生成中')) + (en ? ' · Keep this window open' : ' · 请保持启动器开启')) :
      !id ? (en ? 'Original launch settings' : '沿用基础版启动设置') :
      cached ? (en ? 'Ready · Separate save' : '已生成 · 独立存档') :
      canBuild ? (en ? 'First build takes a few minutes (hardlinked, minimal extra disk). Reused next time.' : '首次勾选组合会自动合并（硬链接省硬盘），下次直接复用。') :
      (en ? 'Use Generate.cmd to configure the build tools.' : '请运行 Generate.cmd 选 4 配置合并工具。');
    var sig = (en ? 'en:' : 'zh:') + packOrder.map(function (k) {
      return k + ':' + (((packs.ready || []).indexOf(k) >= 0) ? '1' : '0');
    }).join(',');
    var existing = container.querySelector('#packList');
    if (existing && existing.dataset.sig === sig) {
      var curStrong = existing.querySelector('.pack-current strong');
      if (curStrong) curStrong.textContent = packName(packs.active, en);
      existing.querySelectorAll('[data-pack]').forEach(function (btn) {
        var key = btn.dataset.pack;
        var checked = selected.indexOf(key) >= 0;
        var ready = (packs.ready || []).indexOf(key) >= 0;
        btn.setAttribute('aria-pressed', String(checked));
        btn.disabled = !!(busy || (!ready && !checked));
        btn.onclick = function () {
          renderPackList(container, packOrder.filter(function (k) { return (selected.indexOf(k) >= 0) !== (k === key); }).join('-'));
        };
      });
      var sumStrong = existing.querySelector('.pack-summary strong');
      var sumSmall = existing.querySelector('.pack-summary small');
      if (sumStrong) sumStrong.textContent = packName(id, en);
      if (sumSmall) sumSmall.textContent = hint;
      var offBtn = existing.querySelector('#packOff');
      var applyBtn = existing.querySelector('#packApply');
      if (offBtn) {
        offBtn.disabled = !!(busy || (!packs.active && !id));
        offBtn.onclick = function () { packDraft = null; if (packs.active) bridge.expansion.select(''); else renderPackList(container, ''); };
      }
      if (applyBtn) {
        applyBtn.disabled = !!disabled;
        applyBtn.textContent = busy ? (en ? 'Building…' : '生成中…') : !cached ? (en ? 'Build & apply' : '合并并启用') : (en ? 'Apply' : '应用选择');
        applyBtn.onclick = function () { packDraft = null; bridge.expansion.select(id); };
      }
      return;
    }
    container.innerHTML =
      '<div id="packList" data-sig="' + esc(sig) + '"><div class="pack-current">' + (en ? 'Active' : '当前启用') +
      '<strong>' + esc(packName(packs.active,en)) + '</strong></div><p>' +
      (en ? 'Check any combination of packs; each combo has its own save. Match your teammates in co-op.' :
       '可自由勾选任意组合，每种组合独立存档。联机时请与队友勾选相同组合。') + '</p>' +
      packOrder.map(function (key) {
        var checked = selected.indexOf(key) >= 0, ready = (packs.ready || []).indexOf(key) >= 0;
        var label = packSingleName(key,en);
        return '<button class="pack-option" data-pack="' + key + '" aria-pressed="' + checked + '"' +
          (busy || (!ready && !checked) ? ' disabled' : '') + '><span>' + esc(label) + '</span>' +
          (!ready ? '<small>' + (en ? 'Not installed' : '未生成') + '</small>' : '<i aria-hidden="true"></i>') + '</button>';
      }).join('') +
      '<div class="pack-summary"><strong>' + esc(packName(id,en)) + '</strong><small>' + hint + '</small></div>' +
      '<div class="pack-actions"><button class="btn-ghost" id="packsFolder">' + (en ? 'Folder' : '打开目录') +
      '</button><button class="btn-ghost" id="packOff"' + (busy || !packs.active && !id ? ' disabled' : '') + '>' +
      (en ? 'Disable all' : '关闭全部') + '</button><button class="btn-ghost primary" id="packApply"' +
      (disabled ? ' disabled' : '') + '>' + (busy ? (en ? 'Building…' : '生成中…') : !cached ?
      (en ? 'Build & apply' : '合并并启用') : (en ? 'Apply' : '应用选择')) + '</button></div></div>';
    container.querySelectorAll('#packList [data-pack]').forEach(function (button) {
      button.onclick = function () {
        var key = button.dataset.pack;
        renderPackList(container, packOrder.filter(function (k) { return (selected.indexOf(k) >= 0) !== (k === key); }).join('-'));
      };
    });
    container.querySelector('#packsFolder').onclick = bridge.expansion.open;
    container.querySelector('#packApply').onclick = function () { packDraft = null; bridge.expansion.select(id); };
    container.querySelector('#packOff').onclick = function () { packDraft = null; if (packs.active) bridge.expansion.select(''); else renderPackList(container, ''); };
  }
  function showPacks(draft) {
    packDraft = typeof draft === 'string' ? draft : null;
    openSettings('expansions');
  }

  function openModal(title, bodyHtml) {
    closeModal();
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
    dlg.addEventListener('click', function (event) {
      var link = event.target.closest('a');
      if (link) {
        event.preventDefault();
        if (/^https?:\/\//i.test(link.href)) bridge.openExternal(link.href);
      } else if (event.target.closest('.now')) {
        dlg.close();
        if (game.updateTo === item.version && game.announcement && game.announcement.tag === item.tag) {
          closeModal(); closeWorkshop(); taskStart(item.game, 'update');
        }
      } else if (event.target.closest('.later,.modal-close')) dlg.close();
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
        titleSpan.innerHTML = '<span class="rh-head-cn">更新日志与历史</span><span class="rh-head-en">RELEASE CHRONICLE</span>';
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

  /* 轮播图的职业介绍：插画、定位、专属机制、起手装备与擅长的武器，底部可去项目主页 */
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
      (slide.href ? '<a class="class-link" data-href="' + esc(slide.href) + '">项目主页与更新说明 →</a>' : '') +
      '</div>');
    var link = document.querySelector('#modalMask .class-link');
    if (link) link.addEventListener('click', function () { bridge.openExternal(link.getAttribute('data-href')); });
  }

  function closeModal() {
    var old = document.getElementById('modalMask');
    if (old) {
      if (old.querySelector('#lobbyDialog')) bridge.lobby.close();
      old.remove();
    }
  }

  /* ================= 创意工坊 =================
     自动从 GitHub 拉取带有专属标识 topic:erdtree-tower-mod 的扩展仓库，
     读取 erdtree-tower-mod.json 清单并支持一键安装/更新/卸载到 plugins/。 */
  var workshopState = { loading: false, error: '', mods: [], query: '', busyRepo: '', topic: 'erdtree-tower-mod' };

  function openWorkshop() {
    if (document.getElementById('workshopDialog')) return;
    workshopState = { loading: true, error: '', mods: [], query: '', scope: 'all', busyRepo: '', topic: 'erdtree-tower-mod' };
    closeModal();
    var mask = el('div', 'modal-mask ws-mask');
    var dlg = el('section', 'set-dialog lobby-dialog ws-page');
    dlg.id = 'workshopDialog';
    dlg.setAttribute('role', 'dialog');
    dlg.setAttribute('aria-modal', 'true');
    dlg.setAttribute('aria-labelledby', 'wsTitle');
    dlg.innerHTML = '<button class="set-close" data-ws="close" aria-label="关闭">' +
      '<svg viewBox="0 0 14 14"><path d="M1 1l12 12M13 1L1 13" stroke="currentColor" stroke-width="1.6"/></svg></button>' +
      '<div class="lobby-body"><header class="lobby-head"><div class="lobby-title"><h2 id="wsTitle">创意工坊</h2>' +
      '<span class="lobby-en">MOD WORKSHOP</span><span class="lobby-rule"></span></div></header>' +
      '<div class="ws-tools"><div class="ws-filters" role="group" aria-label="扩展分类">' +
      ['全部扩展','玩法扩展','纯客户端'].map(function (name,i) {
        return '<button data-ws="filter" data-scope="' + ['all','gameplay','client'][i] + '">' + lobbyIcon(['grid','sword','screen'][i]) + name + '</button>';
      }).join('') + '</div><button class="ws-button ws-local" data-ws="plugins">' + lobbyIcon('package') + '本地插件</button><label class="ws-search">' + lobbyIcon('search') +
      '<input id="wsSearch" aria-label="搜索扩展" placeholder="搜索名称、作者或简介…"></label>' +
      '<button class="ws-button ws-refresh" data-ws="refresh" title="刷新工坊" aria-label="刷新工坊">' + lobbyIcon('refresh') + '</button></div>' +
      '<div class="ws-results"></div></div><dialog class="ws-detail" aria-labelledby="wsDetailTitle"></dialog>';
    mask.appendChild(dlg);
    mask.addEventListener('click', function (e) { if (e.target === mask) closeWorkshop(); });
    document.getElementById('app').appendChild(mask);
    dlg.querySelector('.set-close').focus();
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
    if (!mask) return;
    mask.remove();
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
    dlg.querySelectorAll('[data-scope]').forEach(function (btn) {
      btn.setAttribute('aria-pressed', String(btn.dataset.scope === W.scope));
    });
    var html = W.error ? '<p class="ws-error" role="alert">' + esc(W.error) + '</p>' : '';
    if (!shown.length && !W.error) {
      html += '<p class="ws-empty">' + (W.loading ? '正在加载扩展…' : W.mods.length ? '没有匹配的扩展' : '暂无公开扩展') + '</p>';
    }
    shown.forEach(function (m) {
        var busy = W.busyRepo && W.busyRepo.toLowerCase() === (m.repo || '').toLowerCase();
        var scopeTag = m.scope === 'client' ? '纯客户端' : '玩法扩展';
        var ver = m.version ? 'v' + m.version : '未发布版本';
        var canDownload = !!m.downloadUrl;
        var actionBtn = '';
        if (busy) {
          actionBtn = '<button class="ws-button" disabled>安装中…</button>';
        } else if (m.installed && m.updateAvailable && canDownload) {
          actionBtn = '<button class="ws-button ws-primary" data-ws="install" data-repo="' + esc(m.repo) + '">更新至 ' + esc(ver) + '</button>' +
            '<button class="ws-button" data-ws="uninstall" data-repo="' + esc(m.repo) + '">卸载</button>';
        } else if (m.installed) {
          actionBtn = '<span class="ws-installed">已安装</span>' +
            '<button class="ws-button" data-ws="uninstall" data-repo="' + esc(m.repo) + '">卸载</button>';
        } else if (canDownload) {
          actionBtn = '<button class="ws-button ws-primary" data-ws="install" data-repo="' + esc(m.repo) + '">安装</button>';
        } else {
          actionBtn = '<button class="ws-button" disabled title="该仓库尚未发布包含 .dll 或 .zip 的 Release">暂无发布包</button>';
        }
        var art = W.mods.indexOf(m) % 6 + 1;
        html += '<article class="ws-card"><div class="ws-cover" style="background-image:url(assets/img/tower-banner-' + art + '-art.webp)">' +
          (m.iconUrl ? '<img alt="" src="' + esc(m.iconUrl) + '">' : '') +
          '<span class="ws-scope" title="' + (m.scope === 'client' ? '只在本机生效' : '联机时全队需使用相同版本') + '">' +
          lobbyIcon(m.scope === 'client' ? 'screen' : 'sword') + scopeTag + '</span></div>' +
          '<div class="ws-copy"><button class="ws-name" data-ws="details">' + esc(m.name || m.repo) + '</button>' +
          '<small>' + [m.author, ver, m.stars ? '★ ' + m.stars : ''].filter(Boolean).map(esc).join(' · ') + '</small>' +
          '<p>' + esc(m.description || '') + '</p></div>' +
          '<div class="ws-actions"><button class="ws-link" data-ws="details">详情</button>' +
          (m.htmlUrl ? '<button class="ws-link" data-ws="open" data-url="' + esc(m.htmlUrl) + '">主页 ↗</button>' : '') +
          '<span class="ws-spacer"></span>' + actionBtn + '</div></article>';
    });
    dlg.querySelector('.ws-results').innerHTML = html;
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
      detail.innerHTML = '<button class="ws-button" data-ws="dismiss">关闭</button><h3 id="wsDetailTitle"></h3><small></small><p></p>';
      detail.querySelector('h3').textContent = card.querySelector('.ws-name').textContent;
      detail.querySelector('small').textContent = card.querySelector('small').textContent + ' · ' + card.querySelector('.ws-scope').title;
      detail.querySelector('p').textContent = card.querySelector('p').textContent;
      detail.showModal();
      detail.scrollTop = 0;
      return;
    }
    if (act === 'dismiss') { btn.closest('dialog').close(); return; }
    if (act === 'filter') { workshopState.scope = btn.dataset.scope; btn.closest('.ws-page').querySelector('.ws-results').scrollTop = 0; renderWorkshop(); return; }
    if (act === 'refresh') { workshopState.loading = true; workshopState.error = ''; renderWorkshop(); bridge.workshop.list(workshopState.query || ''); return; }
    if (act === 'plugins') { openSettings('plugins'); return; }
    if (act === 'install') { bridge.workshop.install(btn.getAttribute('data-repo')); return; }
    if (act === 'uninstall') { bridge.workshop.uninstall(btn.getAttribute('data-repo')); return; }
    if (act === 'open') { bridge.workshop.open(btn.getAttribute('data-url')); return; }
  });

  /* ================= 联机大厅 =================
     房间列表由宿主用 Steam 大厅查询（TowerHost.LobbyListAsync），开房 / 加入时宿主写好无缝联机密码再启动游戏。
     lobbyState.view：'list' 房间列表 | 'host' 开房表单 */
  var lobbyState = { view: 'list', loading: false, error: '', rooms: [], version: '', joining: null, mine: null, query: '' };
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
  function lobbyStatus(r) {
    if (!r.sameVersion) return { text: '版本不同', cls: 'ver', blocked: true };
    if (r.full) return { text: '已满', cls: 'full', blocked: true };
    if (r.started) return { text: '旅程中', cls: 'run', blocked: true };
    if (!r.open) return { text: '等待房主开放', cls: 'wait', blocked: true };
    if (r.joinError) return { text: '不可加入', cls: 'full', blocked: true };
    return r.locked ? { text: '需要口令', cls: 'lock', blocked: false } : { text: '可加入', cls: 'ok', blocked: false };
  }
  function roomCode(code) { return String(code || '').replace(/^T(.{4})(.{4})(.{4})(.{4})$/, 'T-$1-$2-$3-$4'); }
  function shareCode(code) {
    return code ? '<div class="lobby-code"><span>' + esc(roomCode(code)) + '</span><button class="lobby-icon-btn" data-lobby="copyCode" data-code="' + esc(code) + '" aria-label="复制房间码" title="复制房间码">' + lobbyIcon('copy') + '</button></div>' : '';
  }

  function openLobby() {
    closeModal();
    lobbyState = { view: 'list', loading: true, error: '', rooms: [], version: '', joining: null, query: '', fresh: true };
    var mask = el('div', 'modal-mask');
    mask.id = 'modalMask';
    /* 法环风：宋体、细金线、悬停时横向淡出的高亮条 */
    var dlg = el('div', 'set-dialog lobby-dialog');
    dlg.id = 'lobbyDialog';
    dlg.setAttribute('role', 'dialog');
    dlg.setAttribute('aria-modal', 'true');
    dlg.setAttribute('aria-label', '联机大厅');
    mask.appendChild(dlg);
    mask.addEventListener('click', function (e) { if (e.target === mask) closeModal(); });
    document.getElementById('app').appendChild(mask);
    renderLobby();
    bridge.lobby.list();
  }

  function filterLobby() {
    var dlg = document.getElementById('lobbyDialog');
    if (!dlg) return;
    var query = (lobbyState.query || '').trim().toLowerCase();
    var matches = [];
    dlg.querySelectorAll('.lobby-room').forEach(function (row, index) {
      var room = lobbyState.rooms[index];
      var match = !query || [room.name, room.host, room.id, room.code].some(function (value) {
        return String(value || '').toLowerCase().indexOf(query) !== -1;
      });
      row.hidden = true;
      if (match) matches.push(row);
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
    if (total) total.textContent = !lobbyState.rooms.length ? '' : query ? count + ' / ' + lobbyState.rooms.length : String(lobbyState.rooms.length);
    var empty = dlg.querySelector('#lobbyNoMatch');
    if (empty) empty.hidden = count > 0;
    var list = dlg.querySelector('.lobby-list');
    if (list) list.hidden = count === 0;
  }

  document.addEventListener('input', function (e) {
    if (e.target.id !== 'lobbySearch') return;
    lobbyState.query = e.target.value;
    lobbyState.page = 0;
    filterLobby();
    var list = document.querySelector('.lobby-list');
    if (list) list.scrollTop = 0;
  });

  function renderLobby() {
    var dlg = document.getElementById('lobbyDialog');
    if (!dlg) return;
    var searchFocused = document.activeElement && document.activeElement.id === 'lobbySearch';
    var searchSelection = searchFocused ? [document.activeElement.selectionStart, document.activeElement.selectionEnd] : null;
    var L = lobbyState;
    var draftName = dlg.querySelector('#lobbyName');
    if (draftName) L.draft = { name: draftName.value, max: dlg.querySelector('#lobbyMax').value, password: dlg.querySelector('#lobbyPassword').value };
    var draftCode = dlg.querySelector('#lobbyCode');
    if (draftCode) L.code = draftCode.value;
    var draft = L.draft || { name: '', max: 4, password: '' };
    var fresh = L.fresh; L.fresh = false;
    var html = '<button class="set-close" data-lobby="close" aria-label="关闭">' +
      '<svg viewBox="0 0 14 14"><path d="M1 1l12 12M13 1L1 13" stroke="currentColor" stroke-width="1.6"/></svg></button>' +
      '<div class="lobby-body" data-view="' + esc(L.view) + '">' +
      '<header class="lobby-head"><div class="lobby-title"><h2>联机大厅</h2>' +
      '<span class="lobby-en">MULTIPLAYER LOBBY' + (L.version ? ' / V' + esc(L.version) : '') + '</span><span class="lobby-rule"></span></div>' +
      '<div class="lobby-sub" role="note">' + esc(steamReminder) + '</div></header>';
    if (L.view === 'host') {
      html += '<div class="lobby-form"><button class="lobby-back" data-lobby="back">' + lobbyIcon('back') + '返回大厅</button>' +
        '<h3>开房邀请好友<em>HOST ROOM</em></h3><p class="lobby-hint">创建后进入游戏，使用联机道具开放世界。好友可以用房间码找到你，公开队伍也会出现在大厅中。</p>' +
        '<label class="lobby-field"><span>房间名</span><input class="inp" id="lobbyName" maxlength="32" placeholder="例如：一起爬塔" value="' + esc(draft.name) + '"></label>' +
        '<div class="lobby-field"><span>人数上限</span><div class="lobby-seg" role="radiogroup" aria-label="人数上限">' +
        [2, 3, 4, 5, 6].map(function (n) { return '<button type="button" role="radio" aria-checked="' + (n === Number(draft.max)) + '" class="' + (n === Number(draft.max) ? 'on' : '') + '" data-lobby="max" data-value="' + n + '">' + n + ' 人</button>'; }).join('') +
        '</div><input type="hidden" id="lobbyMax" value="' + esc(String(Number(draft.max) || 4)) + '"></div>' +
        '<label class="lobby-field"><span>房间口令<em>可选</em></span><input class="inp" id="lobbyPassword" maxlength="32" type="password" placeholder="留空则无需口令" value="' + esc(draft.password) + '">' +
        '<small>填写后不参与快速加入，好友输入口令后才能加入</small></label>' +
        '<div class="lobby-actions"><button class="btn-ghost" data-lobby="back">取消</button>' +
        '<button class="btn-ghost primary" data-lobby="create">开房并启动游戏</button></div></div>';
    } else if (L.view === 'code') {
      html += '<div class="lobby-form"><button class="lobby-back" data-lobby="back">' + lobbyIcon('back') + '返回大厅</button>' +
        '<h3>输入房间码<em>ROOM CODE</em></h3><p class="lobby-hint">粘贴好友分享的完整房间码。房主需要进入游戏并开放联机，房间才能加入。</p>' +
        '<label class="lobby-field"><span>房间码</span><input class="inp lobby-code-input" id="lobbyCode" maxlength="24" placeholder="T-0123-4567-89AB-CDEF" value="' + esc(L.code || '') + '"></label>' +
        '<div class="lobby-actions"><button class="btn-ghost" data-lobby="back">取消</button><button class="btn-ghost primary" data-lobby="findCode">查找并加入</button></div></div>';
    } else {
      var off = L.loading ? ' disabled' : '';
      html += '<div class="lobby-grid"><aside class="lobby-side">' +
        '<button class="lobby-card primary" data-lobby="quick"' + off + '>' + lobbyIcon('bolt') + '<b>快速加入</b><i>QUICK MATCH</i><span>自动匹配未开局的公开队伍</span></button>' +
        '<button class="lobby-card" data-lobby="host"' + off + '>' + lobbyIcon('plus') + '<b>开房邀请好友</b><i>HOST ROOM</i><span>创建房间并启动游戏</span></button>' +
        '<button class="lobby-card" data-lobby="code">' + lobbyIcon('key') + '<b>输入房间码</b><i>ROOM CODE</i><span>粘贴好友分享的房间码</span></button>';
      if (L.mine) {
        html += '<div class="lobby-mine lobby-mine-' + esc(L.mine.state) + (L.mine.state === 'open' && !L.mine.ready ? ' lobby-mine-wait' : '') + '">' +
          '<div class="lobby-mine-head"><i></i>你开的房间<em>MY ROOM</em></div><div class="lobby-mine-name" translate="no">' + esc(L.mine.name) + '</div>' +
          '<div class="lobby-mine-detail">' + esc(L.mine.detail) + '</div>' +
          (L.mine.state === 'open' ? shareCode(L.mine.code) : '') + '</div>';
      }
      html += '<div class="lobby-side-foot">' + (L.version ? '版本不同的房间不能加入' : '同一版本的队友开的房间会显示在这里') + '</div></aside>' +
        '<section class="lobby-col"><div class="lobby-search"><span class="lobby-search-box">' + lobbyIcon('search') +
        '<input class="inp" id="lobbySearch" maxlength="80" aria-label="搜索房间" placeholder="搜索房间名、房主或房间 ID" value="' + esc(L.query || '') + '">' +
        '<button class="lobby-clear" data-lobby="clearSearch" aria-label="清空搜索" title="清空"' + off + '>' + lobbyIcon('close') + '</button></span>' +
        '<button class="btn-ghost" data-lobby="searchRemote" title="填写完整房间名，从 Steam 查询"' + off + '>从 Steam 查找</button>' +
        '<button class="lobby-icon-btn' + (L.loading ? ' spin' : '') + '" data-lobby="refresh" aria-label="刷新" title="刷新"' + off + '>' + lobbyIcon('refresh') + '</button></div>' +
        '<div class="lobby-listhead"><span>公开房间</span><em>ROOM LIST</em><span id="lobbyResults" class="lobby-count-chip" aria-live="polite"></span>' +
        '<span class="lobby-hint">输入即筛选已加载的房间；找不到时填完整房间名，从 Steam 查找</span></div>';
      if (L.error) {
        html += '<div class="lobby-empty">' + lobbyIcon('alert') + '<p>' + esc(L.error) + '</p><button class="btn-ghost" data-lobby="refresh">重试</button></div>';
      } else if (L.loading && !L.rooms.length) {
        html += '<ul class="lobby-skeleton" aria-label="正在向 Steam 查询房间">' + [0, 1, 2, 3, 4].map(function () { return '<li><i></i><span><b></b><em></em></span><u></u></li>'; }).join('') + '</ul>';
      } else if (!L.rooms.length) {
        html += '<div class="lobby-empty">' + lobbyIcon('party') + '<p>暂时没有公开房间</p><button class="btn-ghost primary" data-lobby="host">开一个房间</button></div>';
      } else {
        html += '<ul class="lobby-list' + (fresh ? ' fresh' : '') + '">' + L.rooms.map(function (r, index) {
          var status = lobbyStatus(r);
          var joining = L.joining === r.id;
          var seats = '';
          for (var n = 0; n < Math.min(Number(r.max) || 0, 8); n++) seats += '<i' + (n < r.players ? ' class="on"' : '') + '></i>';
          return '<li class="lobby-room' + (status.blocked ? ' off' : '') + '" style="--i:' + Math.min(index, 12) + '">' +
            '<div class="lobby-index">' + (index < 9 ? '0' : '') + (index + 1) + '</div>' +
            '<div class="lobby-main"><div class="lobby-name">' + (r.locked ? lobbyIcon('lock') : '') + '<span>' + esc(r.name) + '</span></div>' +
            '<div class="lobby-meta"><span>房主</span> <span translate="no">' + esc(r.host || '—') + '</span> · <span>' + esc(r.state || '大赐福') + '</span></div></div>' +
            '<span class="lobby-pill ' + status.cls + '">' + status.text + '</span>' +
            '<div class="lobby-seats" title="' + r.players + ' / ' + r.max + ' 人">' + seats + '<b>' + r.players + '/' + r.max + '</b></div>' +
            (r.code ? '<button class="lobby-icon-btn" data-lobby="copyCode" data-code="' + esc(r.code) + '" aria-label="复制房间码" title="复制房间码 ' + esc(roomCode(r.code)) + '">' + lobbyIcon('copy') + '</button>' : '') +
            (joining
              ? '<div class="lobby-join"><input class="inp lobby-pass" id="lobbyJoinPass" type="password" maxlength="32" placeholder="房间口令">' +
                '<button class="btn-ghost primary" data-lobby="joinConfirm" data-id="' + esc(r.id) + '">加入</button></div>'
              : '<button class="btn-ghost lobby-join-btn' + (status.blocked ? '' : ' primary') + '" data-lobby="join" data-id="' + esc(r.id) + '"' +
                (status.blocked ? ' disabled' : '') + '>加入</button>') +
            '</li>';
        }).join('') + '</ul><div class="lobby-empty" id="lobbyNoMatch" hidden>' + lobbyIcon('search') + '<p>没有匹配的房间，试试其他关键词或刷新列表</p></div>';
      }
      html += '<div id="lobbyPages" class="lobby-pages"></div>' +
        (L.limited ? '<div class="lobby-hint lobby-limited">部分分组仍达到查询上限，列表可能不完整；找不到时请用完整房间名查找。</div>' : '') +
        '</section></div>';
    }
    if (L.busy) html += '<div class="lobby-busy" role="status"><i></i>正在确认房间状态，关闭此窗口可取消…</div>';
    html += '</div>';
    dlg.innerHTML = html;
    if (L.busy) dlg.querySelectorAll('button:not([data-lobby="close"]), input, select').forEach(function (node) { node.disabled = true; });
    filterLobby();
    var focus = (searchFocused && dlg.querySelector('#lobbySearch')) || dlg.querySelector('#lobbyJoinPass') || dlg.querySelector('#lobbyName') || dlg.querySelector('#lobbyCode');
    if (focus) focus.focus();
    if (focus && focus.id === 'lobbySearch' && searchSelection) focus.setSelectionRange(searchSelection[0], searchSelection[1]);
  }

  document.addEventListener('click', function (e) {
    var b = e.target.closest('[data-lobby]');
    if (!b || !document.getElementById('lobbyDialog')) return;
    var act = b.getAttribute('data-lobby');
    var L = lobbyState;
    if (act === 'close') { closeModal(); return; }
    if (L.busy || b.disabled) return;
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
    if (act === 'quick') { L.busy = true; renderLobby(); bridge.lobby.quick(); return; }
    if (act === 'findCode') {
      var code = (document.getElementById('lobbyCode').value || '').trim();
      if (!/^T[0-9A-F]{16}$/i.test(code.replace(/-/g, ''))) { toast('请粘贴完整房间码', 'warn'); return; }
      L.busy = true; renderLobby(); bridge.lobby.code(code); return;
    }
    if (act === 'page') {
      var nextPage = Number(b.getAttribute('data-page'));
      if (!Number.isInteger(nextPage) || nextPage < 0) return;
      L.page = nextPage; filterLobby();
      var pageList = document.querySelector('.lobby-list'); if (pageList) pageList.scrollTop = 0;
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
      L.query = ''; L.remoteQuery = ''; L.loading = true; L.error = ''; renderLobby(); bridge.lobby.list(); return;
    }
    if (act === 'refresh') { if (L.loading) return; L.loading = true; L.error = ''; renderLobby(); bridge.lobby.list(L.remoteQuery || ''); return; }
    if (act === 'host') { L.view = 'host'; renderLobby(); return; }
    if (act === 'back') { L.view = 'list'; renderLobby(); return; }
    if (act === 'create') {
      var name = (document.getElementById('lobbyName').value || '').trim();
      if (!name) { toast('请填写房间名', 'warn'); return; }
      bridge.lobby.host({
        name: name,
        max: parseInt(document.getElementById('lobbyMax').value, 10) || 4,
        password: document.getElementById('lobbyPassword').value || '',
      });
      L.busy = true; renderLobby();
      return;
    }
    var id = b.getAttribute('data-id');
    var room = L.rooms.filter(function (r) { return r.id === id; })[0];
    if (!room) return;
    if (!room.sameVersion || room.full || room.started || !room.open || room.joinError) return;
    if (act === 'join') {
      if (room.locked) { L.joining = id; renderLobby(); return; }
      bridge.lobby.join(id, '');
      L.busy = true; renderLobby();
      return;
    }
    if (act === 'joinConfirm') {
      var pass = document.getElementById('lobbyJoinPass').value || '';
      if (!pass) { toast('请输入房间密码', 'warn'); return; }
      bridge.lobby.join(id, pass);
      L.busy = true; renderLobby();
    }
  });
  document.addEventListener('keydown', function (e) {
    if (e.key !== 'Enter' || e.isComposing || e.target.id === 'lobbySearch' || !document.getElementById('lobbyDialog')) return;
    var confirm = Array.prototype.find.call(document.querySelectorAll('[data-lobby="joinConfirm"], [data-lobby="create"], [data-lobby="findCode"]'), function (button) { return button.offsetParent !== null; });
    if (confirm) confirm.click();
  });

  function closeWikiOverlay() {
    var ov = document.getElementById('wikiOverlay');
    if (ov) ov.classList.add('off');
  }

  function openWikiOverlay() {
    closeModal();
    closeWorkshop();
    var ov = document.getElementById('wikiOverlay');
    if (ov) {
      ov.classList.remove('off');
      ov.classList.remove('wiki-enter');
      void ov.offsetWidth;
      ov.classList.add('wiki-enter');
      return;
    }
    ov = el('div', 'wiki-overlay wiki-enter');
    ov.id = 'wikiOverlay';
    ov.innerHTML =
      '<div class="wiki-head" data-drag>' +
        '<div class="wiki-head-left">' +
          '<span class="wiki-head-diamond" aria-hidden="true"></span>' +
          '<span class="wiki-head-cn">Wiki 百科</span>' +
          '<span class="wiki-head-en">ERDTREE WIKI</span>' +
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
      if (bridge.settings && bridge.settings.action) bridge.settings.action('openWiki');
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
    var ov = document.getElementById('feedbackOverlay');
    if (ov) ov.remove();
  }

  function openFeedbackModal() {
    closeFeedbackModal();
    var ov = el('div', 'fb-overlay');
    ov.id = 'feedbackOverlay';
    ov.innerHTML =
      '<div class="fb-card" role="dialog" aria-modal="true" aria-labelledby="fbTitle">' +
        '<div class="fb-head">' +
          '<div class="fb-head-titles">' +
            '<span class="fb-title-cn" id="fbTitle">游戏问题反馈</span>' +
            '<span class="fb-title-en">ISSUE FEEDBACK</span>' +
          '</div>' +
          '<button type="button" class="modal-close fb-close" aria-label="关闭">' + CONTROL_SVG.close + '</button>' +
        '</div>' +
        '<div class="fb-body">' +
          '<label class="fb-field">' +
            '<span class="fb-label"><span>具体问题描述</span><em class="fb-req">必填</em></span>' +
            '<textarea class="fb-textarea" id="fbDesc" rows="5" maxlength="4000" placeholder="请尽量说明触发场景、使用的职业/拓展包/加载器、单人还是联机、以及闪退或异常现象…"></textarea>' +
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

    function send(localOnly) {
      var descEl = ov.querySelector('#fbDesc');
      var qqEl = ov.querySelector('#fbQq');
      var statusEl = ov.querySelector('#fbStatus');
      var desc = String(descEl.value || '').trim();
      var qq = String(qqEl.value || '').trim();
      if (desc.length < 4) {
        statusEl.className = 'fb-status is-err';
        statusEl.textContent = '请填写至少 4 个字的具体问题描述。';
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
      if (document.getElementById('feedbackOverlay')) { closeFeedbackModal(); return; }
      var wiki = document.getElementById('wikiOverlay');
      if (wiki && !wiki.classList.contains('off')) { closeWikiOverlay(); return; }
      if (document.getElementById('modalMask')) closeModal();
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
    loadRuntime();
    applyLocalSettings();
    bridge.settings.change(key, value);
  }

  function initSetState() {
    setState = {};
    var saved = loadStore();
    (settingsCfg().tabs || []).forEach(function (tb) {
      (tb.groups || []).forEach(function (g) {
        (g.rows || []).forEach(function (r) {
          /* 配置里的 value 是默认值；本地存过的优先（这就是持久化生效的地方） */
          if (r.key) {
            setState[r.key] = (r.key in saved) ? saved[r.key] : r.value;
          }
        });
      });
    });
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

    } else if (r.type === 'select') {
      var sel = el('div', 'sel');
      var btn = el('button', 'sel-btn', esc(String(v)));
      var list = el('div', 'sel-list');
      (r.options || []).forEach(function (o) {
        var it = el('button', 'sel-item' + (o === v ? ' on' : ''), esc(String(o)));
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
      (r.items || []).forEach(function (it) {
        var b2 = el('button', 'btn-ghost' + (it.primary ? ' primary' : ''), esc(it.text || ''));
        b2.addEventListener('click', function () {
          if (it.action === 'openFeedback') { openFeedbackModal(); return; }
          bridge.settings && bridge.settings.action && bridge.settings.action(it.action);
          if (it.href) bridge.openExternal(it.href);
          if (it.action === 'checkUpdate') checkUpdates();
          if (it.action === 'clearCache') {
            setState.cacheUsed = '0 B';
            renderSettings();
          }
        });
        box.appendChild(b2);
      });

    } else if (r.type === 'static') {
      var value = el('span', 'value', esc(String(v)));
      if (r.key === 'gameDir' && v && v !== r.value) {
        value.prepend(el('span', 'er-row-icon', erRowIcon(r)));
      }
      box.appendChild(value);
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

  var ER_TAB_SUB = {
    game: 'GAME SETTINGS',
    expansions: 'EXPANSIONS',
    plugins: 'PLUGINS',
    coop: 'MULTIPLAYER',
    update: 'UPDATES & LOGS',
    troubleshoot: 'TROUBLESHOOTING',
    general: 'GENERAL',
    about: 'ABOUT'
  };

  var ER_STAR_RULE_SVG =
    '<svg class="er-star-svg" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width=".8" aria-hidden="true">' +
      '<path d="M20 8 32 20 20 32 8 20Z M10 10 30 30 M30 10 10 30 M0 20H40 M20 0V40"/>' +
      '<path d="M20 1 21.6 18.4 36 20 21.6 21.6 20 39 18.4 21.6 4 20 18.4 18.4Z" fill="currentColor" stroke="none"/>' +
      '<circle cx="20" cy="20" r="8.5" stroke-opacity=".55"/>' +
    '</svg>';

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

  function erRowIcon(r) {
    var k = String(r.key || '');
    var act = r.items && r.items[0] ? String(r.items[0].action || '') : String(r.action || '');
    if (k === 'network') return ER_TAB_ICONS.coop;
    if (k === 'loader') return erGlyph('<path d="M4 4H10C8 0 15 0 14 4H19V9C24 7 24 15 19 14V20H14C16 15 8 15 10 20H4V14C-1 15 0 7 4 9Z" transform="rotate(22 12 12) scale(.9) translate(1 1)"/>', true);
    if (act === 'chooseGameDir') return erGlyph('<path d="M9 21H5A2 2 0 0 1 3 19V6L6 3H11L14 6H19A2 2 0 0 1 21 8V18L18 21H15 M4 8H11L13 6"/><circle cx="12" cy="14" r="2.1" fill="currentColor"/>');
    if (k === 'gameDir' || act === 'openModLogs' || act === 'seamlessFolder') return erGlyph('<path d="M2 9V6Q2 4 4 4H9L11 6H20Q22 6 22 8V9Z M2 11H22V18Q22 20 20 20H4Q2 20 2 18Z"/>', true);
    if (k === 'dlc') return erGlyph('<path d="M12 2V22M8 22H16M12 13Q5 9 7 4M12 13Q19 9 17 4M12 10 9 3M12 10 15 3M12 15 5 11 2 12M12 15 19 11 22 12M8 10 4 7M16 10 20 7M2 9 4 6 7 4 12 2 17 4 20 6 22 9M9 22Q12 18 12 13 12 18 15 22"/><path d="M1 10 4 9 6 12M23 10 20 9 18 12M4 5 6 8M20 5 18 8M8 3 6 6M16 3 18 6"/>');
    if (k === 'language' || k === 'launcherLanguage') return '<svg viewBox="0 0 18 18" fill="none"><circle cx="9" cy="9" r="6.5" stroke="currentColor" stroke-width="1.2"/><ellipse cx="9" cy="9" rx="3.1" ry="6.5" stroke="currentColor" stroke-width="1.1"/><path d="M2.8 6.8H15.2M2.8 11.2H15.2" stroke="currentColor" stroke-width="1"/></svg>';
    if (k === 'renderer' || k === 'windowSize') return '<svg viewBox="0 0 18 18" fill="none"><rect x="2.5" y="3.5" width="13" height="9" rx="1.4" stroke="currentColor" stroke-width="1.2"/><path d="M6.5 15H11.5M9 12.5V15" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/></svg>';
    if (k === 'prompts' || k.indexOf('key.') === 0) return '<svg viewBox="0 0 18 18" fill="none"><rect x="2.5" y="4.5" width="13" height="9" rx="1.5" stroke="currentColor" stroke-width="1.2"/><path d="M5.5 8H7M9 8H10.5M12 8H12.5M6 11H12" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/></svg>';
    if (k === 'debug' || k === 'reduceMotion' || k === 'closeExit') return '<svg viewBox="0 0 18 18" fill="none"><circle cx="9" cy="9" r="3" stroke="currentColor" stroke-width="1.2"/><path d="M9 2.5V4.5M9 13.5V15.5M2.5 9H4.5M13.5 9H15.5M4.4 4.4L5.8 5.8M12.2 12.2L13.6 13.6M13.6 4.4L12.2 5.8M5.8 12.2L4.4 13.6" stroke="currentColor" stroke-width="1.15" stroke-linecap="round"/></svg>';
    if (k === 'autoCleanDumps' || act === 'crashDumps') return '<svg viewBox="0 0 18 18" fill="none"><path d="M4 5.5H14M6.5 5.5V4C6.5 3.4 7 3 7.5 3H10.5C11 3 11.5 3.4 11.5 4V5.5M5.2 5.5L5.8 14C5.9 14.6 6.4 15 7 15H11C11.6 15 12.1 14.6 12.2 14L12.8 5.5" stroke="currentColor" stroke-width="1.15" stroke-linecap="round"/></svg>';
    if (k === 'autoCheck' || k === 'channel' || k === 'route' || act === 'checkUpdate') return '<svg viewBox="0 0 18 18" fill="none"><path d="M14.5 9A5.5 5.5 0 1 1 12.8 5M13.2 2.8V5.6H10.4" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>';
    if (act === 'exportFeedback' || act === 'openFeedback' || act === 'repairMapSave') return '<svg viewBox="0 0 18 18" fill="none"><path d="M9 2.8L14.5 5.2V9.4C14.5 12.5 12.1 14.8 9 15.8C5.9 14.8 3.5 12.5 3.5 9.4V5.2L9 2.8Z" stroke="currentColor" stroke-width="1.2"/></svg>';
    return '<svg viewBox="0 0 18 18" fill="none"><path d="M9 3L14.5 9L9 15L3.5 9Z" stroke="currentColor" stroke-width="1.15"/><circle cx="9" cy="9" r="1.4" fill="currentColor"/></svg>';
  }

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
      '自动扫描全部运行目录与旅程槽位，筛选处于选地图阶段的记录。修复前自动备份，不改写角色装备与进度。'));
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
        '<span class="mr-empty-title">未能连接到自动扫描服务</span>' +
        '<span class="mr-empty-sub">请确认已使用最新版启动器程序，或直接点击右上角「手动选择…」</span>'));
      return;
    }

    var items = mapRecoveryState.items || [];
    if (!items.length) {
      var sub = mapRecoveryState.totalScanned > 0
        ? '已扫描 ' + mapRecoveryState.totalScanned + ' 份旅程记录，均不在选地图阶段或无需修复'
        : '当前运行目录中没有检测到需要恢复的旅程记录';
      box.appendChild(el('div', 'mr-empty',
        '<span class="mr-empty-title">没有检测到卡在选地图阶段的旅程</span>' +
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

      /* 左侧菜单（法环黄金树徽章 + 铭文页签 + 底部星芒 + 滑动星芒指示条） */
      var menu = el('div', 'set-menu');
      menu.setAttribute('data-tab-sig', tabSig);
      menu.innerHTML =
        '<div class="card-header er-brand-header">' +
          '<img class="er-crest-svg" src="assets/icons/settings-erdtree.svg" alt="">' +
          '<span class="er-brand-sub">ERDTREE TOWER</span>' +
        '</div>' +
        '<div class="er-menu-list"><div class="er-tab-indicator no-anim" aria-hidden="true"></div></div>' +
        '<div class="er-menu-foot">' + ER_STAR_RULE_SVG + '</div>';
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
    var subEn = ER_TAB_SUB[cur.key] || 'SETTINGS';
    content.innerHTML =
      '<div class="card-header">' +
        '<span class="er-title-cn">' + esc(cur.name || '') + '</span>' +
        '<span class="er-title-en">' + esc(subEn) + '</span>' +
        '<div class="er-title-rule"><span class="er-rule-line"></span>' + ER_STAR_RULE_SVG + '<span class="er-rule-line"></span></div>' +
      '</div>';
    var body = el('div', 'set-body');

    (cur.groups || []).forEach(function (g) {
      var grp = el('div', 'set-group');
      if (g.title) grp.appendChild(el('div', 'set-group-title', esc(g.title)));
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
        var hasLabel = !!(r.label && String(r.label).trim());
        var iconHtml = hasLabel ? '<span class="er-row-icon">' + erRowIcon(r) + '</span>' : '';
        var textHtml = '<span class="er-row-text">' + esc(r.label) +
          (r.hint ? '<span class="hint">' + esc(r.hint) + '</span>' : '') + '</span>';
        var lab = el('div', 'label', iconHtml + textHtml);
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
    box.appendChild(el('p', 'repair-intro', '按遇到的现象查看解决办法。涉及替换文件时，先保存并退出游戏。'));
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
    var feedback = el('button', 'btn-ghost', '提交问题反馈');
    feedback.onclick = function () { openFeedbackModal(); };
    tools.appendChild(search); tools.appendChild(feedback);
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
    var link = el('a', 'repair-feedback', '仍未解决？提交问题反馈 ↗');
    link.href = 'https://github.com/tamikip/erdtree-tower/issues';
    box.appendChild(link);
    return box;
  }

  function openSettings(tab) {
    setTab = typeof tab === 'string' ? tab : null;
    closeModal();
    var mask = el('div', 'modal-mask');
    mask.id = 'modalMask';
    var dlg = el('div', 'set-dialog');
    dlg.id = 'setDialog';
    mask.appendChild(dlg);
    mask.addEventListener('click', function (e) {
      if (e.target === mask) closeModal();
      document.querySelectorAll('.sel.open').forEach(function (s) {
        if (!s.contains(e.target)) s.classList.remove('open');
      });
    });
    document.getElementById('app').appendChild(mask);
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
        return '<span>新版本</span> ' + esc(versionText(g.updateTo)) + ' · <a href="#" data-act="update">立即更新</a>';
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
    var t = tasks[key];
    if (t) { t.leaving = true; }
    delete tasks[key];
    bridge.game.cancel(key);
    if (taskTimer) { clearInterval(taskTimer); taskTimer = null; }
    taskRender();
    setTimeout(function () { taskRender(); }, 220);
    if (state.route === 'launcher' && state.game === key) renderLauncher(key);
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
    /* 宿主接管时重新发起（宿主那边已下好、校验过的数据会跳过） */
    if (!simulate) bridge.game.download(key);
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
        btn.classList.remove('is-busy', 'is-paused', 'entering');
      }
    }

    /* 副行：下载中显示 容量 + 「剩余时间/速度」交替闪烁；没任务时还原成定位链接 */
    var ctaSub = document.querySelector('.cta-sub');
    var ckey = btn && btn.getAttribute('data-game');
    var tk = ckey ? tasks[ckey] : null;
    if (ctaSub) {
      if (tk && tk.phase === 'downloading') {
        var left = tk.speed > 0 ? (tk.total - tk.done) / tk.speed : 0;
        ctaSub.innerHTML =
          '<span>' + gb(tk.done) + ' / ' + gb(tk.total) + '</span>' +
          '<span class="altswap">' +
          '<span class="t">剩余 ' + mmss(left) + '</span>' +
          '<span class="s">' + mbps(tk.speed) + '</span></span>';
      } else {
        /* 任务结束/取消后要把下载读数清掉，否则会一直挂着上一次的速度 */
        var want = subRowFor(ckey);
        if (ctaSub.innerHTML !== want) ctaSub.innerHTML = want;
      }
    }

    /* 任务列表：一条任务一个卡片，支持并发。失败态带重试。 */
    var box = document.getElementById('tasks');
    if (box) {
      if (!keys.length) {
        box.classList.add('hide');
        box.innerHTML = '';
      } else {
        box.classList.remove('hide');
        box.innerHTML = '';
        keys.forEach(function (k) {
          var t = tasks[k];
          var g = gameOf(k) || {};
          var node = el('div', 'task' + (t.phase === 'failed' ? ' failed' : '') +
            (t.leaving ? ' leaving' : ''));
          var nm = (g.name || k);
          var head = t.kind === 'update' ? T('task.updating', '正在更新 ') : T('task.downloading', '正在下载 ');

          if (t.phase === 'failed') {
            node.innerHTML =
              '<span class="msg">' + esc(nm) + ' · ' + esc(t.error || '下载失败') + '</span>' +
              '<button class="mini retry" data-tip="重试">' +
              '<svg viewBox="0 0 16 16"><path d="M13 8a5 5 0 1 1-1.5-3.6" fill="none" ' +
              'stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg></button>' +
              '<button class="mini cancel" data-tip="移除">' + CONTROL_SVG.close + '</button>';
            node.querySelector('.retry').addEventListener('click', function () {
              taskRetry(k);
            });
          } else {
            node.innerHTML =
              '<span class="name">' + esc(head + nm) + '</span>' +
              '<span class="pct">' + Math.round(t.percent) + '%</span>' +
              '<button class="mini pp" data-tip="' +
              (t.paused ? '继续' : '暂停') + '">' +
              (t.paused
                ? '<svg viewBox="0 0 16 16"><path d="M4 2.5l10 5.5-10 5.5z"/></svg>'
                : '<svg viewBox="0 0 16 16"><rect x="3" y="2.5" width="4" height="11" rx="1"/>' +
                  '<rect x="9" y="2.5" width="4" height="11" rx="1"/></svg>') +
              '</button>' +
              '<button class="mini cancel" data-tip="取消">' + CONTROL_SVG.close + '</button>' +
              '<i class="bar-mini" style="width:' + t.percent.toFixed(1) + '%"></i>';
            node.querySelector('.pp').addEventListener('click', function () {
              if (t.paused) taskResume(k); else taskPause(k);
            });
          }
          node.querySelector('.cancel').addEventListener('click', function () {
            taskCancel(k);
          });
          box.appendChild(node);
        });
      }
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

  /* ================= 背景切换器（官方 #hyp-background-switcher）=================
     顶部居中、悬停显现，点圆点换背景（可含视频）。
     ============================================================================ */
  function renderBgSwitcher(game) {
    var host = document.getElementById('bgSwitch');
    var dots = document.getElementById('bgDots');
    if (!host || !dots) return;
    var list = (game && game.backgrounds) || [];
    if (list.length < 2) { host.style.display = 'none'; return; }
    host.style.display = '';
    dots.innerHTML = '';
    list.forEach(function (bg, i) {
      var b = el('button', i === state.bgIndex ? 'on' : '');
      b.setAttribute('data-tip', bg.name || ('背景 ' + (i + 1)));
      b.setAttribute('data-tip-place', 'bottom');
      if (bg.art) b.style.backgroundImage = 'url("' + bg.art + '")';
      b.addEventListener('click', function (e) {
        e.stopPropagation();
        state.bgIndex = i;
        Array.prototype.forEach.call(dots.children, function (c, j) {
          c.classList.toggle('on', j === i);
        });
        applyBackground({
          background: bg.art || game.background,
          titleOverlay: bg.titleOverlay !== undefined ? bg.titleOverlay : game.titleOverlay,
          video: bg.video || null,
        }, 0, game.scrim === true, bg.vignette || game.vignette);
        toast(T('bg.switched', '已切换背景') + '：' + (bg.name || (i + 1)), 'success');
      });
      dots.appendChild(b);
    });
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
        launchStates[p.game] = p; renderLaunchProgress(); return;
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
          if (state.route === 'launcher' && state.game === p.game) renderLauncher(p.game);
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
        return;
      }
      if (msg.type === 'workshop' && msg.action === 'state') {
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
      if (msg.type === 'lobby' && msg.action === 'resolved' && p.room) {
        lobbyState.rooms = [p.room]; lobbyState.joining = p.room.id; lobbyState.view = 'list';
        lobbyState.version = p.version || ''; lobbyState.query = ''; lobbyState.page = 0; lobbyState.error = ''; lobbyState.loading = false;
        renderLobby(); return;
      }
      /* 联机大厅的房间列表（或查询失败的原因） */
      if (msg.type === 'lobby' && msg.action === 'rooms') {
        lobbyState.loading = false;
        lobbyState.error = p.error || '';
        lobbyState.rooms = p.rooms || [];
        lobbyState.fresh = true;
        lobbyState.limited = !!p.limited;
        lobbyState.page = 0;
        if (p.version) lobbyState.version = p.version;
        lobbyState.mine = p.mine || null;
        if (lobbyState.joining && !lobbyState.rooms.some(function (r) { return r.id === lobbyState.joining; })) lobbyState.joining = null;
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
                  it.classList.toggle('on', it.textContent === String(rv));
                });
                continue;
              }
              var segBtns = row.querySelectorAll('.seg button');
              if (segBtns.length) {
                segBtns.forEach(function (b) {
                  b.classList.toggle('on', b.textContent === String(rv));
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
          statusEl.innerHTML = '<span>已成功提交给作者，反馈编号：</span><strong translate="no">' + esc(p.id) + '</strong><span>（同时保留了本地备份）</span>' + openBtnHtml;
          if (submitBtn) { submitBtn.textContent = '已完成'; submitBtn.disabled = true; }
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
          if (state.route === 'launcher' && state.game === p.game) renderLauncher(p.game);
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
