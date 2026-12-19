/* ============================================================
   全部可自定义内容都在这个文件里。
   结构与命名对齐官方前端（左侧 .hyp-side-bar / 右侧 .hyp-game-social-media /
   页面 .app-container），几何数值见 css/tokens.css。
   ============================================================ */

/* ============================================================
   黄金树爬塔启动器的界面内容。界面外壳来自 hyp-launcher-ui（MIT，见 ../LICENSE-hyp-launcher-ui.txt）。
   真实的版本、下载进度、更新状态由宿主程序（launcher/Tower.Launcher）通过 bridge 推送。
   ============================================================ */

/* 爬塔按键可选的键（与 src/options.rs 的 KEYS 对应的常用子集） */
var KEY_CHOICES = ['None', 'Home', 'End', 'Insert', 'Delete', 'PageUp', 'PageDown', 'Backspace', 'Tab', 'Enter', 'Space', 'Up', 'Down', 'Left', 'Right', 'LeftCtrl', 'RightCtrl', 'LeftShift', 'RightShift', 'LeftAlt', 'RightAlt'].concat('ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'.split(''), ['Num0', 'Num1', 'Num2', 'Num3', 'Num4', 'Num5', 'Num6', 'Num7', 'Num8', 'Num9', 'NumEnter', 'NumMultiply', 'NumSubtract', 'NumAdd', 'NumDecimal', 'NumDivide']);

window.HOYO_CONFIG = {
  app: {
    name: '黄金树爬塔',
    primaryGame: 'tower',
  },

  sidebar: {
    logo: 'assets/icons/tower-icon.png',
    games: [
      { key: 'tower', name: '黄金树爬塔', icon: 'assets/icons/tower-icon.png' },
    ],
  },

  /* 右侧栏：网址用系统浏览器打开；action 交给宿主。short 是图标下方的小字，label 是悬停提示 */
  social: [
    { icon: 'social-qq', label: 'QQ 交流群', short: 'QQ群', panel:
      '<p>黄金树爬塔玩家交流群</p>' +
      '<p style="user-select:text;font-size:20px;color:#fff">1 群：1127474860</p>' +
      '<p style="user-select:text;font-size:20px;color:#fff">2 群：996356584</p>' +
      '<p>选中群号后按 Ctrl+C 复制，在 QQ 中搜索群号加入。</p>' },
    { icon: 'social-bilibili', label: '作者 B 站', short: 'B站', href: 'https://space.bilibili.com/472900263' },
    { icon: 'social-afdian', label: '爱发电 · 支持作者', short: '爱发电', href: 'https://ifdian.net/a/tamikip' },
    { icon: 'social-github', label: '项目主页', short: '主页', href: 'https://github.com/tamikip/erdtree-tower' },
    { icon: 'social-lobby', label: '联机大厅', short: '大厅', action: 'lobby' },
    { icon: 'social-workshop', label: '创意工坊', short: '工坊', action: 'workshop' },
    { icon: 'social-expansion', label: '拓展包', short: '拓展包', action: 'expansion' },
    { icon: 'social-wiki', label: 'Wiki 百科', short: '百科', action: 'openWiki' },
    { icon: 'social-history', label: '更新日志与历史', short: '更新', action: 'releaseHistory' },
  ],

  windowControls: ['settings', 'minimize', 'close'],

  games: {
    tower: {
      name: '黄金树爬塔',
      background: 'assets/img/tower-bg.webp',
      /* 标题 logo（launcher/make_art.py 生成，2 倍分辨率铺满页面） */
      titleOverlay: 'assets/img/tower-title.png',
      /* 右侧骑士立绘（launcher/make_art.py 生成，透明背景） */
      heroArt: 'assets/img/tower-knight.webp',
      heroSlide: 0,   /* 点立绘弹出的职业介绍：轮播第 1 张（守誓骑士） */
      scrim: true,
      backgrounds: [
        { name: '誓约', art: 'assets/img/tower-bg.webp' },
        { name: '职业', art: 'assets/img/tower-bg-classes.webp' },
      ],
      servers: [],
      pause: false,
      accent: '#d8a848',
      accentInk: '#1a1206',
      chip: null,
      /* 点击轮播图弹出职业介绍（detail 与 native/src/class_ui.rs 的 ROLES 一致，tests/test_launcher_classes.py 检查） */
      carousel: [
        { img: 'assets/img/tower-banner-1.webp', href: 'https://github.com/tamikip/erdtree-tower',
          detail: { name: '守誓骑士', role: '坦克 · 举盾防守', mechanic: ['誓守', '举盾时受到的伤害降低 25%，格挡消耗的精力降低 30%。'], kit: '长剑、斧枪、鸢形盾', bias: '直剑、大剑、斧枪、中盾与大盾', accent: 'rgb(196, 160, 96)' } },
        { img: 'assets/img/tower-banner-2.webp', href: 'https://github.com/tamikip/erdtree-tower',
          detail: { name: '狂战士', role: '重武器 · 硬抗', mechanic: ['狂血', '受击削韧量 -30%。生命低于 50% 时，受到的伤害降低 15%。'], kit: '巨斧、战斧、大皮盾', bias: '斧、大斧、槌、大槌、特大武器', accent: 'rgb(200, 84, 64)' } },
        { img: 'assets/img/tower-banner-3.webp', href: 'https://github.com/tamikip/erdtree-tower',
          detail: { name: '影刃', role: '敏捷 · 致命一击', mechanic: ['影步', '精力恢复加快。致命一击后，伤害提高 20%。弓的射速翻倍，射击不再消耗箭。'], kit: '慈悲短剑、长弓、红棘木盾', bias: '刀、匕首、曲剑、弓', accent: 'rgb(150, 172, 190)' } },
        { img: 'assets/img/tower-banner-4.webp', href: 'https://github.com/tamikip/erdtree-tower',
          detail: { name: '星辉术士', role: '远程法术', mechanic: ['星涌', '每秒回复最大专注的 1%。魔法命中可叠层增伤。交替使用不同魔法叠满时，该次施法每次命中都会引发爆炸。'], kit: '辉石杖、短剑、辉石魔砾、辉石彗星', bias: '法杖与魔法', accent: 'rgb(110, 140, 220)' } },
        { img: 'assets/img/tower-banner-5.webp', href: 'https://github.com/tamikip/erdtree-tower',
          detail: { name: '祷誓者', role: '祷告 · 治疗 · 辅助', mechanic: ['圣誓', '祷告消耗的专注降低 15%。每秒回复最大专注的 1%，战斗胜利时回复最大生命的 10%。'], kit: '短矛、指头圣印记、治疗、燃火', bias: '圣印记、祷告', accent: 'rgb(226, 196, 120)' } },
        { img: 'assets/img/tower-banner-6.webp', href: 'https://github.com/tamikip/erdtree-tower',
          detail: { name: '召唤师', role: '召唤物为核心', mechanic: ['群灵', '召唤物阵亡后可再次召唤其余召唤物。胜利时，每组只要还有成员存活，返还该组骨灰。'], kit: '短剑、熨斗形盾、圣印记、离群野狼与骸骨民兵的骨灰', bias: '骨灰、轻武器', accent: 'rgb(140, 196, 170)' } },
      ],
      /* 公告：宿主检查更新后换成最新版本的更新说明 */
      news: {
        activity: [{ title: '六个职业、Boss 词条与苦难律法', date: '', href: 'https://github.com/tamikip/erdtree-tower' }],
        notice: [{ title: '更新说明见发布页', date: '', href: 'https://github.com/tamikip/erdtree-tower/releases' }],
        info: [{ title: '安装教程与常见问题', date: '', href: 'https://github.com/tamikip/erdtree-tower' }],
      },
      cta: { text: '安装', launchText: '开始游戏', hint: '模组会安装到启动器所在的文件夹' },
      installed: false,
      size: 0,
      patchSize: 0,
      version: '',
      updateTo: null,
      progress: null,
    },
  },

  hub: {
    background: 'assets/img/tower-bg.webp',
    bgDim: 0.3,
    logo: 'assets/icons/tower-icon-192.png',
    description: '艾尔登法环的爬塔 Mod：六个职业、随机词条装备、Boss 词条、誓约与余烬、苦难律法，支持无缝联机。',
    entries: [
      { key: 'tower', name: '黄金树爬塔', card: 'assets/icons/tower-icon-192.png', art: 'assets/img/tower-bg.webp',
        landLogo: 'assets/icons/tower-icon-192.png', page: 'tower' },
    ],
  },

  /* ---------- 多语言 ----------
     key 就是界面文案的查找键；没配到的语言会回退到 zh-CN。
     切换语言由设置里的 lang 项驱动（见 app.js 的 applyLocalSettings）。 */
  locales: {
    'zh-CN': {
      'task.downloading': '正在下载 ',
      'task.updating': '正在更新 ',
      'task.paused': '已暂停',
      'task.retry': '重试',
      'task.install': '安装',
      'task.queuedShort': '排队中',
      'task.queued': '已加入队列，等前面的下载完成',
      'task.preStarted': '已加入预下载，完成后可手动安装',
      'task.preDone': '预下载完成，可以安装了',
      'phase.verifying': '校验中',
      'phase.extracting': '解压中',
      'phase.installing': '安装中',
      'phase.ready': '待安装',
      'menu.launch': '启动游戏',
      'menu.locate': '打开安装目录',
      'menu.verify': '校验文件完整性',
      'menu.uninstall': '卸载',
      'menu.download': '下载',
      'menu.pre': '预下载',
      'menu.launched': '已请求启动',
      'menu.verifying': '开始校验文件…',
      'uninstall.title': '卸载',
      'uninstall.ask': '确定要卸载 ',
      'uninstall.note': '卸载会删除游戏文件，存档默认保留（由宿主决定）。',
      'uninstall.ok': '卸载',
      'uninstall.done': '已卸载',
      'common.cancel': '取消',
      'common.tip': '提示',
      'account.guest': '未登录',
      'account.switch': '切换账号',
      'account.logout': '退出登录',
      'account.settings': '设置',
      'account.quit': '退出启动器',
      'account.quitSent': '已请求退出（需宿主接管）',
      'account.switchSent': '请在宿主里完成账号切换',
      'account.logoutSent': '已请求退出登录',
      'social.opening': '正在用浏览器打开',
      'social.todo': '这里可以接你自己的页面或宿主功能。',
      'social.hint': '在 config 里给这一项加 action 或 panel 字段即可生效。',
      'bg.switched': '已切换背景',
      'server.switched': '已切换到 ',
      'win.needHost': '窗口控制需要宿主 exe（浏览器里不可用）',
    },
    en: {
      'task.downloading': 'Downloading ',
      'task.updating': 'Updating ',
      'task.paused': 'Paused',
      'task.retry': 'Retry',
      'task.install': 'Install',
      'task.queuedShort': 'Queued',
      'task.queued': 'Queued — will start when a slot frees up',
      'task.preStarted': 'Pre-download started; install manually when done',
      'task.preDone': 'Pre-download complete, ready to install',
      'phase.verifying': 'Verifying',
      'phase.extracting': 'Extracting',
      'phase.installing': 'Installing',
      'phase.ready': 'Ready',
      'menu.launch': 'Launch',
      'menu.locate': 'Open folder',
      'menu.verify': 'Verify files',
      'menu.uninstall': 'Uninstall',
      'menu.download': 'Download',
      'menu.pre': 'Pre-download',
      'menu.launched': 'Launch requested',
      'menu.verifying': 'Verifying files…',
      'uninstall.title': 'Uninstall',
      'uninstall.ask': 'Uninstall ',
      'uninstall.note': 'Game files will be removed; saves are kept (host decides).',
      'uninstall.ok': 'Uninstall',
      'uninstall.done': 'Uninstalled',
      'common.cancel': 'Cancel',
      'common.tip': 'Notice',
      'account.guest': 'Not signed in',
      'account.switch': 'Switch account',
      'account.logout': 'Sign out',
      'account.settings': 'Settings',
      'account.quit': 'Quit launcher',
      'account.quitSent': 'Quit requested (host must handle)',
      'account.switchSent': 'Complete sign-in in the host',
      'account.logoutSent': 'Sign-out requested',
      'social.opening': 'Opening in browser: ',
      'social.todo': 'Hook your own page or host feature here.',
      'social.hint': 'Add an action or panel field to this item in config.',
      'bg.switched': 'Background: ',
      'server.switched': 'Switched to ',
      'win.needHost': 'Window controls need the host exe (unavailable in a browser)',
    },
  },

  account: {
    avatar: 'assets/icons/tower-icon.png',
    nick: '褪色者',
    uid: '',
  },

  settings: {
    title: '设置',
    appName: '黄金树爬塔启动器',
    version: '',
    builder: 'Erdtree Tower',
    appIcon: 'assets/icons/tower-icon.png',
    links: [
      { label: '项目主页', href: 'https://github.com/tamikip/erdtree-tower' },
      { label: '第三方开源许可', action: 'openLicenses' },
    ],
    copyright: '黄金树爬塔 · GPL-3.0-or-later。界面外壳基于 hyp-launcher-ui（MIT）。艾尔登法环为其权利人所有。',
    tabs: [
      {
        key: 'game', name: '游戏',
        groups: [
          {
            title: '启动',
            rows: [
              { type: 'static', key: 'network', label: '联机环境', value: 'Steam' },
              { type: 'select', key: 'loader', label: '加载器', value: 'ME3', options: ['ME3', 'YAFSML'] },
              { type: 'static', label: '游戏目录', key: 'gameDir', value: '（未设置）' },
              { type: 'buttons', label: '目录', items: [{ text: '选择游戏目录…', action: 'chooseGameDir' }] },
            ],
          },
          /* 下面几组写进模组目录的 tower-options.ini，游戏启动时读取（用 .cmd 启动也生效） */
          {
            title: 'DLC（下次启动游戏生效）',
            rows: [
              { type: 'select', key: 'dlc', label: '黄金树之影 DLC', hint: '没买 DLC 选「没有 DLC」；联机时队伍里有人没有 DLC，整队都不出 DLC 内容',
                value: '有 DLC', options: ['有 DLC', '没有 DLC'] },
            ],
          },
          {
            title: '界面（下次启动游戏生效）',
            rows: [
              { type: 'select', key: 'language', label: '语言 / Language',
                value: '跟随游戏 / Follow game', options: ['跟随游戏 / Follow game', '简体中文 / Chinese', '繁體中文 / Traditional Chinese', 'English'] },
              { type: 'select', key: 'renderer', label: '界面渲染', hint: '推荐保持「游戏内渲染」，下次启动生效。只在两种情况下改用「独立窗口」：开了插帧／帧生成后模组界面不显示或闪烁；或模组界面鼠标点不动但键盘快捷键正常（常见于小飞机等悬浮窗）。独立窗口需使用无边框或窗口模式，录制界面需用显示器捕获；SteamOS 下固定使用游戏内渲染。', value: '游戏内渲染', options: ['游戏内渲染', '独立窗口'] },
              { type: 'select', key: 'prompts', label: '按键提示',
                value: '键鼠', options: ['键鼠', '手柄'] },
            ],
          },
          {
            title: '调试（下次启动游戏生效）',
            rows: [
              { type: 'switch', key: 'debug', label: '调试模式', value: false },
            ],
          },
          {
            title: '按键（下次启动游戏生效）',
            rows: [
              { type: 'select', key: 'key.settle', label: '快速结算', hint: '暂离并结束本局', value: 'Home', options: KEY_CHOICES },
              { type: 'select', key: 'key.map', label: '开关爬塔地图', value: 'F3', options: KEY_CHOICES },
              { type: 'select', key: 'key.archive', label: '旅程档案', value: 'J', options: KEY_CHOICES },
              { type: 'select', key: 'key.build', label: '构筑面板（地图界面）', value: 'C', options: KEY_CHOICES },
              { type: 'select', key: 'key.debug', label: '调试菜单', value: 'Delete', options: KEY_CHOICES },
              { type: 'select', key: 'key.recover', label: '入场自救', hint: '仅用于单人战斗入场等待；不会跳关或结算奖励', value: 'F7', options: KEY_CHOICES },
              { type: 'select', key: 'key.skip', label: '跳过本关', hint: '战斗中视为胜利，直接到三选一；联机只有房主能用', value: 'End', options: KEY_CHOICES },
            ],
          },
        ],
      },
      {
        key: 'plugins', name: '插件',
        groups: [
          {
            title: '额外 DLL 插件（下次启动游戏生效）',
            rows: [
              { type: 'plugins' },
              { type: 'buttons', label: '',
                items: [{ text: '添加 DLL…', action: 'addPluginDll', primary: true }, { text: '添加插件文件夹…', action: 'addPluginFolder' },
                  { text: '打开插件文件夹', action: 'openPlugins' }] },
            ],
          },
          {
            title: '说明',
            rows: [
              { type: 'static', label: '单个 DLL', value: '连同同名的配置文件、同名文件夹一起复制' },
              { type: 'static', label: '文件夹', value: '整个文件夹复制，顶层每个 DLL 都登记，用不到的关掉' },
            ],
          },
        ],
      },
      {
        key: 'coop', name: '联机',
        groups: [
          {
            title: '内置无缝联机（Seamless Co-op，随整合包提供）',
            rows: [
              { type: 'static', label: '版本', key: 'erscInfo', value: '—' },
              { type: 'buttons', label: '',
                items: [{ text: '下载页', action: 'seamlessDownload' }, { text: '打开 SeamlessCoop 文件夹', action: 'seamlessFolder' },
                  { text: '打开配置文件', action: 'seamlessIni' }] },
            ],
          },
          {
            title: '联机设置（保存在包内 config，下次启动生效）',
            rows: [
            ],
          },
          {
            title: '多人缩放（爬塔预设，每多一名玩家增加的百分比）',
            rows: [
              { type: 'input', key: 'ersc.enemy_health_scaling', label: '敌人生命', value: '35', numeric: true, min: 0, max: 1000, placeholder: '0～1000（%）' },
              { type: 'input', key: 'ersc.enemy_damage_scaling', label: '敌人伤害', value: '0', numeric: true, min: 0, max: 1000, placeholder: '0～1000（%）' },
              { type: 'input', key: 'ersc.enemy_posture_scaling', label: '敌人韧性', value: '15', numeric: true, min: 0, max: 1000, placeholder: '0～1000（%）' },
              { type: 'input', key: 'ersc.boss_health_scaling', label: 'Boss 生命', value: '100', numeric: true, min: 0, max: 1000, placeholder: '0～1000（%）' },
              { type: 'input', key: 'ersc.boss_damage_scaling', label: 'Boss 伤害', value: '0', numeric: true, min: 0, max: 1000, placeholder: '0～1000（%）' },
              { type: 'input', key: 'ersc.boss_posture_scaling', label: 'Boss 韧性', value: '20', numeric: true, min: 0, max: 1000, placeholder: '0～1000（%）' },
            ],
          },
        ],
      },
      {
        key: 'update', name: '更新',
        groups: [
          {
            title: '模组文件',
            rows: [
              { type: 'switch', key: 'autoCheck', label: '启动时自动检查更新', value: true },
              { type: 'seg', key: 'channel', label: '更新通道',
                value: '正式版', options: ['正式版', '抢先测试版'] },
              { type: 'seg', key: 'route', label: '下载线路',
                value: '自动', options: ['自动', 'Cloudflare', 'GitCode', 'GitHub'] },
              { type: 'static', label: '整合包版本', key: 'version', value: '—' },
              { type: 'static', label: '启动器版本', key: 'launcherVersion', value: '—' },
              { type: 'static', label: '更新状态', key: 'updateStatus', value: '尚未检查' },
              { type: 'buttons', label: '更新',
                items: [{ text: '检查更新', action: 'checkUpdate', primary: true }, { text: '校验并修复文件', action: 'verify' }, { text: '更新日志与历史', action: 'releaseHistory' }] },
              { type: 'buttons', label: '游戏问题反馈', hint: '导出近期游戏日志、闪退记录和版本信息，仅保存到本机。',
                items: [{ text: '导出反馈包', action: 'exportFeedback', primary: true }] },
              { type: 'buttons', label: '日志',
                items: [{ text: 'Mod 日志目录', action: 'openModLogs' }, { text: '启动器日志目录', action: 'openLogs' }] },
              { type: 'buttons', label: '崩溃转储', hint: '游戏崩溃时 Windows 可能留下几 GB 的 .dmp 文件，堆在 C 盘',
                items: [{ text: '检查并清理', action: 'crashDumps' }] },
            ],
          },
        ],
      },
      {
        key: 'troubleshoot', name: '问题修复',
        groups: [{ title: '地图卡档恢复', rows: [
          { type: 'buttons', label: '旅程恢复',
            items: [{ text: '修复地图卡档…', action: 'repairMapSave' }] },
        ] }, { rows: [{ type: 'troubleshoot' }] }],
      },
      {
        key: 'general', name: '常规',
        groups: [
          {
            title: '界面',
            rows: [
              { type: 'select', key: 'launcherLanguage', label: '启动器语言 / Launcher language', value: '自动 / Auto', options: ['自动 / Auto', '简体中文', '繁體中文', 'English'] },
              { type: 'select', key: 'windowSize', label: '启动器窗口大小', value: '1280 × 720', options: ['960 × 540', '1280 × 720', '1600 × 900', '1920 × 1080'] },
              { type: 'switch', key: 'closeExit', label: '启动游戏后关闭启动器', value: false },
              { type: 'switch', key: 'reduceMotion', label: '减少界面动效', hint: '关闭呼吸、闪烁等循环动画', value: false },
            ],
          },
        ],
      },
      {
        key: 'about', name: '关于',
        groups: [{ rows: [{ type: 'about' }] }],
      },
    ],
  },
};
