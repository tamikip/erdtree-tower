/* ============================================================
   全部可自定义内容都在这个文件里。
   结构与命名对齐官方前端（左侧 .hyp-side-bar / 右侧 .hyp-game-social-media /
   页面 .app-container），几何数值见 css/tokens.css。
   ============================================================ */

/* ============================================================
   黄金树爬塔启动器的界面内容。界面外壳来自 hyp-launcher-ui（MIT，见 ../LICENSE-hyp-launcher-ui.txt）。
   真实的版本、下载进度、更新状态由宿主程序（launcher/Tower.Launcher）通过 bridge 推送。
   ============================================================ */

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

  /* 右侧栏：上段核心功能 + 下段社区外链；网址用系统浏览器打开，action 交给宿主 */
  social: [
    { icon: 'social-lobby', label: '联机大厅', short: '大厅', group: 'tools', action: 'lobby' },
    { icon: 'social-workshop', label: '创意工坊', short: '工坊', group: 'tools', action: 'workshop' },
    { icon: 'social-wiki', label: 'Wiki 百科', short: '百科', group: 'tools', action: 'openWiki' },
    { icon: 'social-history', label: '更新日志与历史', short: '更新日志', group: 'tools', action: 'releaseHistory' },
    { icon: 'social-qq', label: 'QQ 交流群', short: 'QQ群', group: 'community', panel:
      '<div class="qq-row"><span>1 群</span><b translate="no">1127474860</b><button class="btn-ghost" data-copy="1127474860">复制</button></div>' +
      '<div class="qq-row"><span>2 群</span><b translate="no">996356584</b><button class="btn-ghost" data-copy="996356584">复制</button></div>' },
    { icon: 'social-bilibili', label: '作者 B 站', short: 'B站', group: 'community', href: 'https://space.bilibili.com/472900263' },
    { icon: 'social-afdian', label: '爱发电 · 支持作者', short: '爱发电', group: 'community', href: 'https://ifdian.net/a/tamikip' },
    { icon: 'social-github', label: '项目主页', short: '主页', group: 'community', href: 'https://github.com/tamikip/erdtree-tower' },
  ],

  windowControls: ['settings', 'minimize', 'close'],

  games: {
    tower: {
      name: '黄金树爬塔',
      background: 'assets/img/tower-bg-astral.webp',
      /* 星夜主图已自带居中 ELDEN RING · 黄金树爬塔 标志与雕像，不再叠加旧标题与骑士立绘 */
      titleOverlay: null,
      heroArt: null,
      heroSlide: 0,
      scrim: true,
      backgrounds: [
        { name: '星夜', art: 'assets/img/tower-bg-astral.webp' },
        { name: '黄金树', art: 'assets/img/tower-bg-erdtree.webp' },
      ],
      servers: [],
      pause: false,
      accent: '#e6cf93',
      accentInk: '#081022',
      chip: null,
      /* 点击轮播图弹出职业介绍（detail 与 native/src/class_ui.rs 的 ROLES 一致，tests/test_launcher_classes.py 检查） */
      carousel: [
        { img: 'assets/img/tower-banner-1.webp',
          detail: { name: '守誓骑士', role: '坦克 · 举盾防守', mechanic: ['誓守', '举盾减伤 25%，格挡耗精降低 30%。不动如山：防反时霸体、减伤 50%。守护者：提高仇恨，8 米内队友和召唤物减伤 15%。'], kit: '长剑、斧枪、鸢形盾', bias: '直剑、大剑、斧枪、中盾与大盾', accent: 'rgb(196, 160, 96)' } },
        { img: 'assets/img/tower-banner-2.webp',
          detail: { name: '狂战士', role: '重武器 · 硬抗', mechanic: ['狂血', '受击削韧量 -30%。生命低于 50% 时，受到的伤害降低 15%。'], kit: '巨斧、战斧、大皮盾', bias: '斧、大斧、槌、大槌、特大武器', accent: 'rgb(200, 84, 64)' } },
        { img: 'assets/img/tower-banner-3.webp',
          detail: { name: '影刃', role: '敏捷 · 致命一击', mechanic: ['影步', '精力恢复加快，处决后增伤 20%。弓射速翻倍且不耗箭。影袭：翻滚或后撤步后 2 秒内首次近战命中增伤 30%、削韧提高 80%。背刺：从背后攻击增伤 20%。'], kit: '打刀、慈悲短剑、长弓、红棘木盾', bias: '刀、匕首、曲剑、弓', accent: 'rgb(150, 172, 190)' } },
        { img: 'assets/img/tower-banner-4.webp',
          detail: { name: '星辉术士', role: '远程法术', mechanic: ['星涌', '每秒回复最大专注的 1%。魔法命中可叠层增伤。交替使用不同魔法叠满时，该次施法每次命中都会引发爆炸。'], kit: '辉石杖、短剑、辉石魔砾、辉石彗星', bias: '法杖与魔法', accent: 'rgb(110, 140, 220)' } },
        { img: 'assets/img/tower-banner-5.webp',
          detail: { name: '祷誓者', role: '祷告 · 治疗 · 辅助', mechanic: ['圣誓', '祷告消耗的专注降低 15%。每秒回复最大专注的 1%，战斗胜利时回复最大生命的 10%。'], kit: '短矛、指头圣印记、治疗、燃火', bias: '圣印记、祷告', accent: 'rgb(226, 196, 120)' } },
        { img: 'assets/img/tower-banner-6.webp',
          detail: { name: '召唤师', role: '召唤物为核心', mechanic: ['群灵', '召唤物阵亡后可再次召唤其余召唤物。胜利时，每组只要还有成员存活，返还该组骨灰。'], kit: '短剑、熨斗形盾、圣印记、离群野狼与骸骨民兵的骨灰', bias: '骨灰、轻武器', accent: 'rgb(140, 196, 170)' } },
        { img: 'assets/img/tower-banner-7.webp',
          detail: { name: '死瞳', role: '弓箭 · 标记引爆', mechanic: ['死瞳', '射箭更快，射击不消耗弹药。手里有瞳时拉满弓蓄力：2 秒强化这一箭，3 秒再强化（射出消耗 1 枚瞳）。大弓也能使用连续射击与宿灵射击。'], kit: '黑弓、死瞳匕首、小圆盾、箭/毒蛇箭与弩箭、亡骨面具与黑夜骑兵铠甲', bias: '弓、长弓、大弓、匕首', accent: 'rgb(196, 52, 60)' } },
        { img: 'assets/img/tower-banner-8.webp',
          detail: { name: '愚者', role: '变身 · 窃影幻化', mechanic: ['千面窃影', '击败敌人收录影牌（V 切牌、B 唤出替身并潜行减伤 30%）。战斗奖励获强敌变身卡，按 N 变身、[ / ] 切换形态并触发流派羁绊。'], kit: '打刀、熨斗形盾、黑刀全套', bias: '匕首、法杖、曲剑、刀、怪物变身卡', accent: 'rgb(174, 138, 224)' } },
      ],
      /* 公告：宿主检查更新后换成最新版本的更新说明 */
      news: {
        notice: [
          { title: '查看最新版本说明与更新历史', date: '更新', action: 'releaseHistory' },
          { title: '拓展包组合现已移至「设置 → 拓展包」', date: '提示', action: 'expansions' },
        ],
        info: [
          { title: '安装教程', action: 'openGuide' },
          { title: '职业、词条、余烬图鉴', action: 'openWiki' },
          { title: '卡档修复与常见问题', action: 'troubleshoot' },
        ],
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
    background: 'assets/img/tower-bg-astral.webp',
    bgDim: 0.26,
    logo: 'assets/icons/tower-icon-192.png',
    description: '艾尔登法环的爬塔 Mod，支持无缝联机。',
    entries: [
      { key: 'tower', name: '黄金树爬塔', card: 'assets/icons/tower-icon-192.png', art: 'assets/img/tower-bg-astral.webp',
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
      { label: 'Wiki 百科', href: 'https://wiki.paper2gal.com' },
      { label: '项目主页', href: 'https://github.com/tamikip/erdtree-tower' },
      { label: '第三方开源许可', action: 'openLicenses' },
    ],
    copyright: '黄金树爬塔 · GPL-3.0-or-later。界面外壳基于 hyp-launcher-ui（MIT）。艾尔登法环为其权利人所有。',
    tabs: [
      {
        key: 'game', name: '游戏', note: '改动在下次启动游戏时生效',
        groups: [
          {
            title: '启动',
            rows: [
              { type: 'static', label: '游戏目录', key: 'gameDir', value: '（未设置）', items: [{ text: '更改…', action: 'chooseGameDir' }] },
              { type: 'seg', key: 'loader', label: '加载器', value: 'ME3', options: ['ME3', 'YAFSML'] },
              { type: 'seg', key: 'dlc', label: '黄金树之影 DLC', hint: '联机时只要有一人没有 DLC，全队都不会出 DLC 内容',
                value: '有 DLC', options: ['有 DLC', '没有 DLC'] },
            ],
          },
          /* 下面几组写进模组目录的 tower-options.ini，游戏启动时读取（用 .cmd 启动也生效） */
          {
            title: '界面',
            rows: [
              { type: 'select', key: 'language', label: '游戏内语言 / Language',
                value: '跟随游戏 / Follow game', options: ['跟随游戏 / Follow game', '简体中文 / Chinese', '繁體中文 / Traditional Chinese', 'English'] },
              { type: 'seg', key: 'prompts', label: '按键提示',
                value: '键鼠', options: ['键鼠', '手柄'] },
              { type: 'seg', key: 'renderer', label: '界面渲染', hint: '开插帧后模组界面闪烁、不显示或鼠标点不动，再换「独立窗口」。游戏要用无边框或窗口模式，录像用显示器捕获；SteamOS 不支持', value: '游戏内渲染', options: ['游戏内渲染', '独立窗口'] },
              { type: 'switch', key: 'wipeout', label: '结算动画', hint: '击杀最后一个敌人时播放子弹时间终结演出（仅游戏内渲染模式生效）', value: true },
            ],
          },
          {
            title: '按键',
            rows: [
              { type: 'key', key: 'key.map', label: '爬塔地图', value: 'F3' },
              { type: 'key', key: 'key.archive', label: '旅程档案', value: 'J' },
              { type: 'key', key: 'key.build', label: '构筑面板', hint: '在地图界面里按', value: 'C' },
              { type: 'key', key: 'key.chat', label: '队伍聊天 / 语音', hint: '联机时打开队伍聊天框', value: 'T' },
              { type: 'key', key: 'key.suspend', label: '暂退保存', hint: '保存进度并暂退回大赐福', value: 'F6' },
              { type: 'key', key: 'key.settle', label: '快速结算', hint: '结束本局，回到大赐福', value: 'Home' },
              { type: 'key', key: 'key.possess_toggle', label: '愚者 · 变身 / 解除', hint: '手柄：LB+L3 或 L3+R3', value: 'N' },
              { type: 'key', key: 'key.possess_prev', label: '愚者 · 上一形态', hint: '战斗中切换可触发弹刀招架', value: 'LeftBracket' },
              { type: 'key', key: 'key.possess_next', label: '愚者 · 下一形态', hint: '战斗中切换可触发弹刀招架', value: 'RightBracket' },
              { type: 'key', key: 'key.possess_skill', label: '愚者 · 技能修饰键', hint: '变身中按住此键 + 1~4 放技能', value: 'F' },
              { type: 'key', key: 'key.fool_cycle', label: '愚者 · 切换影牌', hint: '按住 Shift 反切；手柄 LB+↑', value: 'V' },
              { type: 'key', key: 'key.fool_summon', label: '愚者 · 消耗唤影', hint: '战斗中唤出替身；手柄 LB+↓', value: 'B' },
            ],
          },
          {
            title: '调试',
            rows: [
              { type: 'switch', key: 'debug', label: '调试模式', value: false },
              { type: 'key', key: 'key.debug', label: '调试菜单', value: 'Delete' },
              { type: 'key', key: 'key.skip', label: '跳过本关', hint: '算作胜利，直接进三选一。联机只有房主能用', value: 'End' },
            ],
          },
        ],
      },
      {
        key: 'expansions', name: '拓展包', note: '改动在下次启动游戏时生效',
        groups: [{ rows: [{ type: 'expansions' }] }],
      },
      {
        key: 'plugins', name: '插件', note: '改动在下次启动游戏时生效',
        groups: [
          {
            rows: [
              { type: 'plugins' },
              { type: 'buttons', label: '',
                items: [{ text: '添加 DLL…', action: 'addPluginDll', primary: true }, { text: '添加插件文件夹…', action: 'addPluginFolder' },
                  { text: '打开插件文件夹', action: 'openPlugins' }] },
            ],
          },
        ],
      },
      {
        key: 'coop', name: '联机', note: '改动在下次启动游戏时生效',
        groups: [
          {
            rows: [
              { type: 'static', key: 'network', label: '联机环境', value: 'Steam' },
            ],
          },
          {
            title: '多人难度',
            note: '队伍里每多一个人，敌人数值增加多少',
            rows: [
              { type: 'input', key: 'ersc.enemy_health_scaling', label: '敌人生命', value: '150', numeric: true, min: 0, max: 1000, unit: '%' },
              { type: 'input', key: 'ersc.enemy_damage_scaling', label: '敌人伤害', value: '0', numeric: true, min: 0, max: 1000, unit: '%' },
              { type: 'input', key: 'ersc.enemy_posture_scaling', label: '敌人韧性', value: '40', numeric: true, min: 0, max: 1000, unit: '%' },
              { type: 'input', key: 'ersc.boss_health_scaling', label: 'Boss 生命', value: '150', numeric: true, min: 0, max: 1000, unit: '%' },
              { type: 'input', key: 'ersc.boss_damage_scaling', label: 'Boss 伤害', value: '0', numeric: true, min: 0, max: 1000, unit: '%' },
              { type: 'input', key: 'ersc.boss_posture_scaling', label: 'Boss 韧性', value: '40', numeric: true, min: 0, max: 1000, unit: '%' },
            ],
          },
        ],
      },
      {
        key: 'update', name: '更新',
        groups: [
          {
            title: '版本',
            rows: [
              { type: 'static', label: '整合包版本', key: 'version', value: '—' },
              { type: 'static', label: '启动器版本', key: 'launcherVersion', value: '—' },
              { type: 'static', label: '更新状态', key: 'updateStatus', value: '尚未检查', items: [{ text: '检查更新', action: 'checkUpdate', primary: true }] },
            ],
          },
          {
            title: '更新方式',
            rows: [
              { type: 'switch', key: 'autoCheck', label: '启动时自动检查更新', value: true },
              { type: 'seg', key: 'channel', label: '更新通道',
                value: '正式版', options: ['正式版', '抢先测试版'] },
              { type: 'seg', key: 'route', label: '下载线路', hint: '下载慢或失败时换一条',
                value: '自动', options: ['自动', 'GitCode', 'GitHub'] },
            ],
          },
          {
            title: '其他',
            rows: [
              { type: 'buttons', label: '校验文件', hint: '重新下载缺失或损坏的模组文件', items: [{ text: '校验并修复文件', action: 'verify' }] },
              { type: 'buttons', label: '历史版本', hint: '查看更新内容，或退回旧版', items: [{ text: '查看历史', action: 'releaseHistory' }] },
              { type: 'buttons', label: '清理无用资源', hint: '自动清理超过 7 天的缓存和未使用的旧组合包资源。手动清理前可预览。', items: [{ text: '扫描缓存', action: 'cleanPackCache' }] },
              { type: 'buttons', label: '法魂与 ERTE 单包', hint: '保留存档和已合并版本。重建时需重新下载。', items: [{ text: '检查单包资源', action: 'cleanPackSources' }] },
            ],
          },
        ],
      },
      {
        key: 'troubleshoot', name: '问题修复',
        groups: [
          {
            title: '反馈与日志',
            rows: [
              { type: 'buttons', label: '反馈问题', hint: '写清楚出了什么问题，日志会自动附上（已去掉个人信息）',
                items: [{ text: '提交问题反馈', action: 'openFeedback', primary: true }, { text: '仅导出反馈包', action: 'exportFeedback' }] },
              { type: 'buttons', label: '日志',
                items: [{ text: 'Mod 日志', action: 'openModLogs' }, { text: '启动器日志', action: 'openLogs' }] },
            ],
          },
          {
            title: '卡档修复',
            rows: [
              { type: 'mapRecovery' },
            ],
          },
          {
            title: '崩溃文件',
            note: '游戏崩溃后 Windows 会在 C 盘留下 .dmp 文件，单个可能有几 GB',
            rows: [
              { type: 'switch', key: 'autoCleanDumps', label: '自动清理', hint: '启动时删除超过 200 MB 或 7 天前的，留最近 1 个小文件供反馈用', value: true },
              { type: 'buttons', label: '手动清理', items: [{ text: '检查并清理', action: 'crashDumps' }] },
            ],
          },
          { rows: [{ type: 'troubleshoot' }] },
        ],
      },
      {
        key: 'general', name: '常规',
        groups: [
          {
            rows: [
              { type: 'select', key: 'launcherLanguage', label: '启动器语言 / Launcher language', value: '自动 / Auto', options: ['自动 / Auto', '简体中文', '繁體中文', 'English'] },
              { type: 'select', key: 'windowSize', label: '窗口大小', value: '1280 × 720', options: ['960 × 540', '1280 × 720', '1600 × 900', '1920 × 1080'] },
              { type: 'seg', key: 'background', label: '界面背景', value: '星夜', options: ['星夜', '黄金树'],
                hint: '主页、设置、大厅与工坊同步切换' },
              { type: 'seg', key: 'settingsBackdrop', label: '设置页背景', value: '适中', options: ['鲜明', '适中', '压暗', '纯色'],
                hint: '大厅和工坊同款。看字费劲就往后选，纯色没有图和星光' },
              { type: 'switch', key: 'closeExit', label: '启动游戏后关闭启动器', value: false },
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
