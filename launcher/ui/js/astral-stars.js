/* Painterly 60 FPS Astral Nokron atmosphere (1:1 ported from in-game title_fx.rs):
   - 5 counter-flowing multi-octave domain-warped fBm cosmic nebula mist clouds
   - Soft pre-baked Gaussian starlight & 4-point optical star flares (56 sky stars + 20 rising cyan wisps)
   - Breathing golden apex star flare + central citadel cyan shimmer (Home)
   - Whisper-thin silver shooting stars in the upper night sky
   - Home background 黄金树 (daytime) swaps all of that for tumbling golden leaves and a breathing trunk glow
   - Automatically renders behind the full-screen pages too: Settings, Lobby, Workshop (no cursor glare) */
(function () {
  var homeCanvas = document.getElementById('astralStars');
  if (!homeCanvas || !homeCanvas.getContext) return;
  if (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;

  // ── 1. Procedural sprite generators (identical math to native/src/title_fx.rs) ──
  function makeCanvas(w, h) {
    var c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    return c;
  }

  function hash2(ix, iy, seed) {
    var n = (Math.imul(ix | 0, 374761393) ^ Math.imul(iy | 0, 668265263) ^ Math.imul(seed | 0, 1442695041)) >>> 0;
    n = Math.imul(n ^ (n >>> 13), 1274126177) >>> 0;
    return ((n ^ (n >>> 16)) >>> 0) / 4294967295;
  }

  function smoothNoise(x, y, seed) {
    var ix = Math.floor(x);
    var iy = Math.floor(y);
    var fx = x - ix;
    var fy = y - iy;
    var ux = fx * fx * (3 - 2 * fx);
    var uy = fy * fy * (3 - 2 * fy);
    var a = hash2(ix, iy, seed);
    var b = hash2(ix + 1, iy, seed);
    var c = hash2(ix, iy + 1, seed);
    var d = hash2(ix + 1, iy + 1, seed);
    return (a + (b - a) * ux) + ((c + (d - c) * ux) - (a + (b - a) * ux)) * uy;
  }

  function fbm(x, y, seed) {
    var sum = 0;
    var amp = 0.52;
    for (var oct = 0; oct < 4; oct++) {
      sum += smoothNoise(x, y, seed + oct * 31) * amp;
      x *= 2.03;
      y *= 2.03;
      amp *= 0.5;
    }
    return sum;
  }

  function buildAlphaMask(size, fn) {
    var out = new Uint8ClampedArray(size * size);
    var half = (size - 1) * 0.5;
    for (var y = 0; y < size; y++) {
      var ny = (y - half) / half;
      for (var x = 0; x < size; x++) {
        var nx = (x - half) / half;
        var d = Math.hypot(nx, ny);
        var a = d >= 1 ? 0 : fn(nx, ny, d);
        out[y * size + x] = Math.max(0, Math.min(255, Math.round(a * 255)));
      }
    }
    return out;
  }

  function tintSprite(mask, size, rgb) {
    var c = makeCanvas(size, size);
    var g = c.getContext('2d');
    var img = g.createImageData(size, size);
    var d = img.data;
    var r = rgb[0], gr = rgb[1], b = rgb[2];
    for (var i = 0, p = 0; i < mask.length; i++, p += 4) {
      d[p] = r;
      d[p + 1] = gr;
      d[p + 2] = b;
      d[p + 3] = mask[i];
    }
    g.putImageData(img, 0, 0);
    return c;
  }

  var GLOW_SIZE = 64;
  var NEBULA_SIZE = 192; // silky fBm cloud, super fast one-time bake

  var glowMask = buildAlphaMask(GLOW_SIZE, function (dx, dy, d) {
    return Math.exp(-d * d * 7.5) * (1 - d) * (1 - d);
  });

  var flareMask = buildAlphaMask(GLOW_SIZE, function (dx, dy, d) {
    var core = Math.exp(-d * d * 20.0);
    var rayH = 0.62 * Math.exp(-Math.abs(dy) * 26.0 - Math.abs(dx) * 3.4);
    var rayV = 0.62 * Math.exp(-Math.abs(dx) * 26.0 - Math.abs(dy) * 3.4);
    var edge = (1 - d) * (1 - d);
    return Math.min(1, core + rayH + rayV) * edge;
  });

  var nebulaMask = buildAlphaMask(NEBULA_SIZE, function (nx, ny, d) {
    var wx = fbm(nx * 2.2 + 3.4, ny * 2.2 + 1.7, 17);
    var wy = fbm(nx * 2.2 + 8.2, ny * 2.2 + 5.1, 43);
    var n = fbm(nx * 2.8 + wx * 1.35, ny * 2.8 + wy * 1.35, 91);
    var wispy = Math.pow(Math.max(0, Math.min(1, (n - 0.34) / 0.38)), 1.15);
    var radial = Math.pow(Math.max(0, 1 - d * d), 1.5);
    return wispy * radial;
  });

  // Pre-tinted sprite palettes (exact RGBs from title_fx.rs)
  var MOTE_RGBS = [
    [234, 244, 255],
    [176, 210, 255],
    [252, 230, 184],
    [150, 232, 255]
  ];
  var glowSprites = MOTE_RGBS.map(function (rgb) { return tintSprite(glowMask, GLOW_SIZE, rgb); });
  var flareSprites = MOTE_RGBS.map(function (rgb) { return tintSprite(flareMask, GLOW_SIZE, rgb); });
  var apexGlow = tintSprite(glowMask, GLOW_SIZE, [255, 232, 178]);
  var apexFlare = tintSprite(flareMask, GLOW_SIZE, [255, 246, 218]);
  var beamGlow = tintSprite(glowMask, GLOW_SIZE, [130, 226, 255]);
  var starHeadFlare = tintSprite(flareMask, GLOW_SIZE, [238, 247, 255]);

  var NEB_LAYERS = [
    // [baseX, baseY, driftSpeedX, swayY, halfWFrac, halfHFrac, rgb, baseAlpha]
    [0.22, 0.18,  0.015, 0.016, 0.38, 0.27, [105, 155, 255], 0.38],
    [0.78, 0.16, -0.013, 0.014, 0.40, 0.26, [156, 174, 255], 0.35],
    [0.48, 0.12,  0.011, 0.012, 0.34, 0.22, [188, 224, 255], 0.30],
    [0.62, 0.25, -0.017, 0.013, 0.32, 0.21, [130, 218, 255], 0.28],
    [0.35, 0.23,  0.009, 0.011, 0.30, 0.20, [246, 220, 174], 0.19]
  ];
  var nebSprites = NEB_LAYERS.map(function (l) { return tintSprite(nebulaMask, NEBULA_SIZE, l[6]); });

  // ── 2. Particles & shooting stars state ──
  function rand(a, b) { return a + Math.random() * (b - a); }

  function spawnSkyMote(initial) {
    var r = Math.random();
    var tint = r < 0.48 ? 0 : (r < 0.78 ? 1 : 2);
    var flare = Math.random() < 0.28;
    return {
      kind: 0,
      x: rand(0.03, 0.97),
      y: initial ? rand(0.03, 0.46) : rand(0.38, 0.49),
      vx: rand(-0.0045, 0.0045),
      vy: -rand(0.0035, 0.0105),
      size: flare ? rand(10.0, 20.0) : rand(5.5, 13.0),
      phase: rand(0, Math.PI * 2),
      freq: rand(0.55, 1.55),
      sway: rand(0.0018, 0.006),
      tint: tint,
      flare: flare
    };
  }

  function spawnBeamWisp(initial) {
    var flare = Math.random() < 0.22;
    return {
      kind: 1,
      x: 0.50 + rand(-0.075, 0.075),
      y: initial ? rand(0.34, 0.59) : rand(0.54, 0.60),
      vx: rand(-0.003, 0.003),
      vy: -rand(0.014, 0.032),
      size: flare ? rand(8.5, 15.0) : rand(5.5, 12.0),
      phase: rand(0, Math.PI * 2),
      freq: rand(0.9, 2.0),
      sway: rand(0.003, 0.009),
      tint: 3,
      flare: flare
    };
  }

  function spawnShootingStar() {
    var leftToRight = Math.random() < 0.5;
    var x = leftToRight ? rand(0.06, 0.48) : rand(0.52, 0.94);
    var y = rand(0.03, 0.28);
    var speed = rand(0.28, 0.42);
    var angle = leftToRight ? rand(0.24, 0.44) : (Math.PI - rand(0.24, 0.44));
    return {
      x: x,
      y: y,
      vx: Math.cos(angle) * speed,
      vy: Math.sin(angle) * speed,
      age: 0,
      life: rand(0.95, 1.45),
      gold: Math.random() < 0.32
    };
  }

  var motes = [];
  for (var i = 0; i < 56; i++) motes.push(spawnSkyMote(true));
  for (var j = 0; j < 20; j++) motes.push(spawnBeamWisp(true));
  /* 黄金树背景：树冠落下的金叶，正反两面颜色不同，边落边翻 */
  function leafSprite(light, dark) {
    var c = makeCanvas(48, 24);
    var g = c.getContext('2d');
    var fill = g.createLinearGradient(0, 4, 0, 20);
    fill.addColorStop(0, light);
    fill.addColorStop(1, dark);
    g.fillStyle = fill;
    g.beginPath();
    g.moveTo(2, 13);
    g.bezierCurveTo(12, 1, 32, 2, 46, 11);
    g.bezierCurveTo(33, 21, 14, 23, 2, 13);
    g.fill();
    return c;
  }
  var leafFront = leafSprite('#fff0c4', '#f0c674');
  var leafBack = leafSprite('#f3d08a', '#d3a04e');

  function spawnLeaf(initial) {
    var near = Math.random() < 0.18;            // 少数离镜头近的：大一点、快一点
    return {
      x: 0.66 + rand(-0.32, 0.30),
      y: initial ? rand(0.14, 0.78) : rand(0.12, 0.40),
      vx: rand(-0.004, 0.010),
      vy: near ? rand(0.034, 0.050) : rand(0.014, 0.028),
      size: near ? rand(4.4, 6.0) : rand(1.8, 3.4),
      phase: rand(0, Math.PI * 2),
      freq: rand(0.5, 1.2),
      sway: rand(0.010, 0.024),
      age: initial ? 2 : 0
    };
  }
  var leaves = [];
  for (var k = 0; k < 28; k++) leaves.push(spawnLeaf(true));

  var stars = [];
  var nextStarIn = rand(0.6, 1.4);

  // ── 3. Canvas sizing helpers (Home + optional Settings overlay canvas) ──
  var homeCtx = homeCanvas.getContext('2d');
  var homeW = 1, homeH = 1;
  var setCanvas = null, setCtx = null, setW = 1, setH = 1;

  function sizeCanvas(c, ctx) {
    var rect = c.getBoundingClientRect();
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    var cw = Math.max(1, Math.floor(rect.width));
    var ch = Math.max(1, Math.floor(rect.height));
    var pw = Math.floor(cw * dpr);
    var ph = Math.floor(ch * dpr);
    if (c.width !== pw || c.height !== ph) {
      c.width = pw;
      c.height = ph;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    return [cw, ch];
  }

  /* 最上面的全屏页（从工坊打开设置时，设置盖在工坊上面） */
  function topPage() {
    var pages = document.querySelectorAll('.sky-page');
    return pages[pages.length - 1] || null;
  }

  function ensureSettingsCanvas(dlg) {
    var overlay = dlg.parentElement;
    if (!overlay || overlay.classList.contains('off') || overlay.style.display === 'none') return false;
    var rect = dlg.getBoundingClientRect();
    if (rect.width < 200 || rect.height < 200) return false;
    if (!setCanvas || setCanvas.parentElement !== dlg) {
      setCanvas = dlg.querySelector('.astral-stars-settings');
      if (!setCanvas) {
        setCanvas = document.createElement('canvas');
        setCanvas.className = 'astral-stars-settings';
        setCanvas.setAttribute('aria-hidden', 'true');
        dlg.insertBefore(setCanvas, dlg.firstChild);
      }
      setCtx = setCanvas.getContext('2d');
    }
    var sz = sizeCanvas(setCanvas, setCtx);
    setW = sz[0];
    setH = sz[1];
    return true;
  }

  function resizeHome() {
    var sz = sizeCanvas(homeCanvas, homeCtx);
    homeW = sz[0];
    homeH = sz[1];
  }
  resizeHome();
  window.addEventListener('resize', resizeHome);

  function drawSprite(ctx, spr, cx, cy, hw, hh, alpha) {
    if (alpha <= 0.008) return;
    ctx.globalAlpha = Math.max(0, Math.min(1, alpha));
    ctx.drawImage(spr, cx - hw, cy - hh, hw * 2, hh * 2);
  }

  function renderScene(ctx, w, h, t, isSettings) {
    ctx.clearRect(0, 0, w, h);
    ctx.save();
    ctx.globalCompositeOperation = 'screen';

    var scale = Math.max(0.65, Math.min(1.6, h / 1080));
    var master = isSettings ? 0.78 : 1.0;

    // 1. 5 counter-flowing domain-warped fBm cosmic nebula clouds across the upper sky
    var span = 0.96;
    for (var n = 0; n < NEB_LAYERS.length; n++) {
      var l = NEB_LAYERS[n];
      var phase = n * 1.45;
      var rawU = ((l[0] - 0.02 + t * l[2]) % span + span) % span;
      var nx = 0.02 + rawU;
      var edge = Math.min(1, rawU / 0.16) * Math.min(1, (span - rawU) / 0.16);
      var ny = l[1] + Math.sin(t * 0.12 + phase) * l[3];
      var pulse = 0.78 + 0.22 * Math.sin(t * 0.15 + phase);
      drawSprite(
        ctx,
        nebSprites[n],
        nx * w,
        ny * h,
        l[4] * w,
        l[5] * h,
        master * l[7] * edge * pulse
      );
    }

    ctx.globalCompositeOperation = 'lighter';

    // 2. Breathing golden apex star flare + central citadel cyan shimmer (Home background)
    if (!isSettings) {
      var apexPulse = 0.5 + 0.5 * Math.sin(t * 0.40);
      var ax = w * 0.50;
      var ay = h * 0.115;
      drawSprite(ctx, apexGlow, ax, ay, (58 + 14 * apexPulse) * scale, (58 + 14 * apexPulse) * scale, 0.22 + 0.14 * apexPulse);
      drawSprite(ctx, apexFlare, ax, ay, (42 + 11 * apexPulse) * scale, (42 + 11 * apexPulse) * scale, 0.34 + 0.20 * apexPulse);

      var beamPulse = 0.5 + 0.5 * Math.sin(t * 0.46 + 1.2);
      var bx = w * 0.50;
      var by = h * 0.555;
      drawSprite(ctx, beamGlow, bx, by, (48 + 10 * beamPulse) * scale, (48 + 10 * beamPulse) * scale, 0.18 + 0.12 * beamPulse);
    }

    // 3. Soft Gaussian starry sky motes & central citadel wisps
    for (var mIdx = 0; mIdx < motes.length; mIdx++) {
      var m = motes[mIdx];
      if (isSettings && m.kind === 1) continue;
      var sinV = Math.sin(t * m.freq + m.phase);
      var twinkle = 0.25 + 0.75 * sinV * sinV;
      var yFade = m.kind === 0
        ? Math.max(0, Math.min(1, (m.y - 0.01) / 0.07)) * Math.max(0, Math.min(1, (0.49 - m.y) / 0.12))
        : Math.max(0, Math.min(1, (m.y - 0.30) / 0.12)) * Math.max(0, Math.min(1, (0.60 - m.y) / 0.06));
      var alpha = master * yFade * Math.min(0.86, twinkle * 0.70);
      if (alpha <= 0.015) continue;
      var half = m.size * scale * (0.85 + 0.25 * twinkle);
      var spr = m.flare ? flareSprites[m.tint] : glowSprites[m.tint];
      drawSprite(ctx, spr, m.x * w, m.y * h, half, half, alpha);
    }

    // 4. Luminous silver-cyan & pale-gold shooting stars across the night sky
    ctx.lineCap = 'round';
    for (var sIdx = 0; sIdx < stars.length; sIdx++) {
      var s = stars[sIdx];
      var u = Math.max(0, Math.min(1, s.age / s.life));
      var env = Math.min(1, u / 0.14) * Math.min(1, (1 - u) / 0.38);
      var sa = Math.min(1, master * env * 1.05);
      if (sa <= 0.015) continue;
      var hx = s.x * w;
      var hy = s.y * h;
      var tailTime = 0.34;
      var tx = hx - s.vx * w * tailTime;
      var ty = hy - s.vy * h * tailTime;
      var midRgb = s.gold ? '250,220,156' : '176,220,255';
      var endRgb = s.gold ? '236,190,110' : '132,192,255';

      // Soft outer bloom trail
      var haloGrad = ctx.createLinearGradient(hx, hy, tx, ty);
      haloGrad.addColorStop(0, 'rgba(' + midRgb + ',' + (sa * 0.44).toFixed(3) + ')');
      haloGrad.addColorStop(0.45, 'rgba(' + endRgb + ',' + (sa * 0.16).toFixed(3) + ')');
      haloGrad.addColorStop(1, 'rgba(' + endRgb + ',0)');
      ctx.globalAlpha = 1;
      ctx.strokeStyle = haloGrad;
      ctx.lineWidth = Math.max(3.6, 5.8 * scale);
      ctx.beginPath();
      ctx.moveTo(hx, hy);
      ctx.lineTo(tx, ty);
      ctx.stroke();

      // Bright razor core streak
      var coreGrad = ctx.createLinearGradient(hx, hy, tx, ty);
      coreGrad.addColorStop(0, 'rgba(255,253,246,' + sa.toFixed(3) + ')');
      coreGrad.addColorStop(0.32, 'rgba(' + midRgb + ',' + (sa * 0.68).toFixed(3) + ')');
      coreGrad.addColorStop(1, 'rgba(' + endRgb + ',0)');
      ctx.strokeStyle = coreGrad;
      ctx.lineWidth = Math.max(1.5, 2.3 * scale);
      ctx.beginPath();
      ctx.moveTo(hx, hy);
      ctx.lineTo(tx, ty);
      ctx.stroke();

      drawSprite(ctx, s.gold ? apexGlow : glowSprites[0], hx, hy, 22 * scale, 22 * scale, sa * 0.62);
      drawSprite(ctx, s.gold ? apexFlare : starHeadFlare, hx, hy, 18 * scale, 18 * scale, sa);
    }

    ctx.restore();
  }

  /* 黄金树背景（白天）：没有星云、星星和流星 */
  function renderTree(ctx, w, h, t) {
    ctx.clearRect(0, 0, w, h);
    ctx.save();
    var scale = Math.max(0.65, Math.min(1.6, h / 1080));
    ctx.globalCompositeOperation = 'screen';
    var pulse = 0.5 + 0.5 * Math.sin(t * 0.40);
    drawSprite(ctx, apexGlow, w * 0.705, h * 0.47, (150 + 16 * pulse) * scale, (300 + 24 * pulse) * scale, 0.05 + 0.10 * pulse);
    ctx.globalCompositeOperation = 'source-over';
    for (var i = 0; i < leaves.length; i++) {
      var f = leaves[i];
      var alpha = Math.min(1, f.age / 1.6) * Math.max(0, Math.min(1, (0.80 - f.y) / 0.12)) * 0.78;
      if (alpha <= 0.015) continue;
      var turn = Math.sin(t * f.freq * 1.7 + f.phase);
      var half = f.size * scale * 1.5;
      ctx.save();
      ctx.globalAlpha = alpha;
      ctx.translate(f.x * w, f.y * h);
      ctx.rotate(f.phase + Math.sin(t * f.freq + f.phase) * 0.9);
      ctx.scale(1, 0.22 + 0.78 * Math.abs(turn));
      ctx.drawImage(turn >= 0 ? leafFront : leafBack, -half, -half / 2, half * 2, half);
      ctx.restore();
    }
    ctx.restore();
  }

  // ── 4. 60 FPS animation loop (automatically suspends when hidden/minimized or game is running in foreground) ──
  var elapsed = 0;
  var lastTs = performance.now();
  var rafId = 0;

  function shouldSuspend() {
    if (document.hidden) return true;
    if (document.documentElement.hasAttribute('data-game-running') && !document.hasFocus()) return true;
    return false;
  }

  function tick(ts) {
    rafId = 0;
    if (shouldSuspend()) return;
    var dt = Math.max(0, Math.min(0.05, (ts - lastTs) / 1000));
    lastTs = ts;
    elapsed += dt;

    for (var i = 0; i < motes.length; i++) {
      var m = motes[i];
      var swayV = Math.cos(elapsed * m.freq + m.phase) * m.sway;
      m.x += (m.vx + swayV) * dt;
      m.y += m.vy * dt;
      if (m.kind === 0) {
        if (m.y < 0.01 || m.x < 0.02 || m.x > 0.98) motes[i] = spawnSkyMote(false);
      } else {
        if (m.y < 0.30 || m.x < 0.36 || m.x > 0.64) motes[i] = spawnBeamWisp(false);
      }
    }

    for (var li = 0; li < leaves.length; li++) {
      var f = leaves[li];
      f.age += dt;
      f.x += (f.vx + Math.cos(elapsed * f.freq + f.phase) * f.sway) * dt;
      f.y += f.vy * dt;
      if (f.y > 0.80) leaves[li] = spawnLeaf(false);
    }

    nextStarIn -= dt;
    if (nextStarIn <= 0 && stars.length < 3) {
      stars.push(spawnShootingStar());
      nextStarIn = rand(1.6, 3.6);
    }
    for (var s = stars.length - 1; s >= 0; s--) {
      stars[s].age += dt;
      stars[s].x += stars[s].vx * dt;
      stars[s].y += stars[s].vy * dt;
      if (stars[s].age >= stars[s].life || stars[s].y > 0.58) {
        stars.splice(s, 1);
      }
    }

    /* 一次只画看得见的那一张：全屏页开着就画它（背景选了纯色就不画）；百科盖住主页，或主页换了别的背景时都不画 */
    var page = topPage();
    var wiki = document.getElementById('wikiOverlay');
    if (page && page.getAttribute('data-backdrop') === 'plain') {
      /* 不画 */
    } else if (page && ensureSettingsCanvas(page) && setCtx) {
      if (page.getAttribute('data-scene') === 'erdtree') renderTree(setCtx, setW, setH, elapsed);
      else renderScene(setCtx, setW, setH, elapsed, true);
    } else if (!homeCanvas.hidden && !(wiki && !wiki.classList.contains('off'))) {
      if (homeW <= 1 || homeH <= 1) resizeHome();
      if (homeCanvas.getAttribute('data-scene') === 'erdtree') renderTree(homeCtx, homeW, homeH, elapsed);
      else renderScene(homeCtx, homeW, homeH, elapsed, false);
    }

    rafId = requestAnimationFrame(tick);
  }

  function scheduleTick() {
    if (shouldSuspend()) {
      if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
      return;
    }
    if (!rafId) {
      lastTs = performance.now();
      rafId = requestAnimationFrame(tick);
    }
  }

  document.addEventListener('visibilitychange', scheduleTick);
  window.addEventListener('focus', scheduleTick);
  window.addEventListener('blur', scheduleTick);
  window.addEventListener('tower-game-state', scheduleTick);
  scheduleTick();
})();
