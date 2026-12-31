(function () {
  'use strict';
  var bridge = window.hoyoBridge;
  bridge.onMessage(function (msg) {
    if (!msg || msg.type !== 'game' || msg.action !== 'chooseLegacy') return;
    var p = msg.payload, items = p.items, en = document.documentElement.lang === 'en-US';
    var names = en ? {Vagabond:'Oathkeeper',Hero:'Berserker',Samurai:'Shadowblade',Astrologer:'Star Mage',
      Prophet:'Prophet',Confessor:'Summoner',DeadEye:'Deadeye',Fool:'Fool'} :
      {Vagabond:'守誓骑士',Hero:'狂战士',Samurai:'影刃',Astrologer:'星辉术士',
        Prophet:'祷誓者',Confessor:'召唤师',DeadEye:'死瞳',Fool:'愚者'};
    function t(zh, english) { return en ? english : zh; }
    function source(id) {
      return id.split('-').map(function (k) {
        return {base:t('基础包','Base'),erte:'ERTE',convergence:t('法魂','Convergence'),shs:t('剑心修罗','Shura')}[k];
      }).join(' + ');
    }
    function add(parent, tag, cls, label) {
      var node = document.createElement(tag);
      node.className = cls;
      if (label != null) node.textContent = label;
      parent.appendChild(node);
      return node;
    }
    function level(xp) {
      var lv = 0;
      while (lv < 10 && xp >= 100 + lv * 25) { xp -= 100 + lv * 25; lv++; }
      return lv;
    }
    function ranked(c) { return Object.keys(c.xp).sort(function (a,b) { return c.xp[b] - c.xp[a]; }); }
    var selected = 0, dialog = add(document.body,'dialog','inherit');
    dialog.setAttribute('aria-labelledby','inheritTitle');
    var header = add(dialog,'header','');
    var title = add(header,'div','');
    add(title,'h2','',t('继承局外养成','Inherit progression')).id = 'inheritTitle';
    add(title,'p','',t('选择一份旧档，进游戏后先载入空白角色。已有爬塔记录的角色会跳过继承。','Load an empty character first. Characters with existing progress will skip inheritance.'));
    add(header,'span','dest', (p.shura ? t('剑心修罗','Shura') : t('主包','Main')) + '  ·  ' + p.network);
    var targets = p.targets, target;
    if (items.length && Array.isArray(targets)) {
      title.querySelector('p').textContent = targets.length
        ? t('选择旧档和接收角色。点击继承后，启动前写入养成。','Choose a save and an empty slot. Progress is written before launch.')
        : t('请先直接启动，创建角色并进入大赐福，开局前退出游戏。再按住 Shift 点击「开始游戏」。','Launch, create a character and exit at Roundtable Hold before starting a run. Then Shift-click Play.');
    }
    var close = add(header,'button','exit','×');
    close.setAttribute('aria-label',t('取消启动','Cancel launch'));
    var content = add(dialog,'div','inherit-body');
    var left = add(content,'div','sources'), panel = add(content,'section','preview');
    panel.setAttribute('aria-live','polite');
    var cards = [];
    function render() {
      cards.forEach(function (b,i) { b.setAttribute('aria-pressed',String(i===selected)); });
      var c = items[selected];
      panel.replaceChildren();
      var head = add(panel,'div','record');
      add(head,'h3','',t('职业熟练度','Mastery'));
      var total = ranked(c).reduce(function (n,k) {return n+c.xp[k];},0);
      add(head,'span','',total.toLocaleString()+' XP');
      var rows = add(panel,'div','mastery');
      ranked(c).forEach(function (k) {
        var row = add(rows,'div','profession'), lv = level(c.xp[k]);
        add(row,'span','',names[k]);
        var bar = add(row,'div','track');
        add(bar,'i','').style.width = (lv * 10) + '%';
        add(row,'b','', 'Lv. ' + lv);
        add(row,'small','',c.xp[k].toLocaleString() + ' XP');
      });
      var stats = add(panel,'div','stats');
      [[t('已学铭刻','Traits'),c.traits],[t('已锻造核心','Cores'),c.cores],[t('武器偏好','Preferences'),c.training]].forEach(function (entry) {
        var stat = add(stats,'div','');
        add(stat,'strong','',entry[1]);
        add(stat,'span','',entry[0]);
      });
    }
    if (items.length) {
      add(left,'h3','',t('旧档','Previous saves') + '  ·  ' + items.length);
      var list = add(left,'div','save-list scroll');
      items.forEach(function (c,i) {
        var card = add(list,'button','save');
        cards.push(card);
        add(card,'strong','',source(c.profile) + '  ·  ' + t('角色 ','Slot ') + (c.slot < 10 ? '0' : '') + c.slot);
        var main = ranked(c)[0];
        add(card,'span','',names[main] + '  Lv. ' + level(c.xp[main]) + '   ·   ' + (c.solo ? t('单机','Solo') : p.network) +
            (c.retained ? t('  ·  旧副本','  ·  Archived') : ''));
        add(card,'time','',c.modified);
        card.onclick = function () { selected = i; render(); };
        card.onkeydown = function (e) {
          if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
          e.preventDefault();
          var next = cards[i + (e.key === 'ArrowDown' ? 1 : -1)];
          if (next) { next.focus(); next.click(); }
        };
      });
      render();
    } else {
      content.replaceChildren();
      content.classList.add('empty');
      title.querySelector('p').textContent = t('当前模式下没有找到可读取的局外养成。','No readable progression found for this mode.');
      add(content,'h3','',t('暂无可继承的养成','No progression available'));
      add(content,'p','',t('请检查旧包的存档目录，或直接启动游戏。','Check your old installation or launch without importing.'));
    }
    var note = add(dialog,'div','inherit-note');
    if (items.length && Array.isArray(targets)) {
      var line = add(note,'label','destination');
      if (targets.length) {
        add(line,'span','',t('接收角色','Import into'));
        target = add(line,'select','');
        if (targets.length > 1) add(target,'option','',t('选择空白角色','Choose an empty slot')).value = '';
        targets.forEach(function (item,i) {
          add(target,'option','', t('角色 ','Slot ') + item.slot + '  ·  ID ' + item.id + '  ·  ' + item.modified).value = String(i);
        });
      } else add(line,'span','',t('暂未找到空白角色，已有进度的角色不会被覆盖。','No empty slot found. Existing progress is protected.'));
    }
    if (p.invalid) add(note,'p','warning',t('已跳过无法读取的记录 ','Unreadable records skipped · ') + p.invalid);
    add(note,'p','',t('继承职业熟练度、开局护符选择、大卢恩、武器偏好和铭刻。','Includes mastery, starting talisman choices, Great Rune, weapon preferences and inscriptions.'));
    add(note,'p','',t('原档保留。角色等级、背包、旅程进度、战绩、称号和幻化不随档转移。','Old saves stay intact. Character level, inventory, runs, history, titles and appearance stay behind.'));
    var footer = add(dialog,'footer','');
    function end(answer) {
      if (!dialog.open) return;
      dialog.close(); dialog.remove();
      bridge.game.inheritance(p.request, answer);
    }
    add(footer,'button','back',t('取消启动','Cancel launch')).onclick = close.onclick = function () { end('cancel'); };
    add(footer,'button','skip',t('不继承，直接启动','Launch without importing')).onclick = function () { end('skip'); };
    if (items.length && (!targets || target)) {
      var take = add(footer,'button','take',t('继承并启动','Inherit and launch'));
      if (target) {
        target.onchange = function () { take.disabled = !target.value; };
        target.onchange();
      }
      take.onclick = function () { end(target ? selected + ':' + target.value : selected); };
    }
    dialog.oncancel = function (e) { e.preventDefault(); end('cancel'); };
    dialog.showModal();
    if (cards.length) cards[0].focus();
    bridge.game.inheritance(p.request,'visible');
  });
})();
