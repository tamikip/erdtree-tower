/**
 * Erdtree Tower 玩家问题反馈中转 Worker（Cloudflare Workers）
 *
 * 链路：启动器 POST multipart/form-data → 本 Worker 校验与限频 →
 *       1) 将脱敏日志 .zip 写入作者的【私有 GitHub 仓库】uploads/YYYY-MM/ 目录
 *       2) 自动在同一个私有仓库创建一条 Issue（含 QQ、问题描述、环境摘要、日志直链）
 *
 * 玩家端无需 GitHub 账号、无需登录，且客户端不包含任何 Token。
 *
 * 必填 Secret（在 Cloudflare Dashboard → Worker → Settings → Variables & Secrets 中配置）：
 *   GITHUB_TOKEN  —— Fine-grained PAT（仅授予该私有仓库 Contents: Read & Write、Issues: Read & Write）
 *
 * 必填环境变量（wrangler.toml 或 Dashboard 中配置）：
 *   GITHUB_OWNER  —— GitHub 用户名（例如 tamikip）
 *   GITHUB_REPO   —— 接收反馈的【私有】仓库名（例如 erdtree-tower-feedback）
 *   GITHUB_BRANCH —— 存放日志附件的分支名（默认 main）
 */

const MAX_DESC_LEN = 4000;
const MAX_QQ_LEN = 32;
const MAX_TEXT_LEN = 12000;
const MAX_ZIP_BYTES = 4 * 1024 * 1024; // 4 MB
const RATE_WINDOW_MS = 60_000;         // 同 IP 每分钟最多 3 次
const RATE_MAX_REQ = 3;

const ipHits = new Map();

const PRIVATE_PATTERNS = [
  /(?:password|passwd|token|authorization|secret|密码|口令)["']?\s*[:=].*/gi,
  /[a-z]:[\\/]+Users[\\/]+[^\\/\r\n]+/gi,
  /(?<!\d)7656119\d{10}(?!\d)/g,
];

function redact(text) {
  let s = String(text || '');
  for (const re of PRIVATE_PATTERNS) s = s.replace(re, '[redacted]');
  return s;
}

function json(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: { 'Content-Type': 'application/json; charset=utf-8' },
  });
}

function checkRateLimit(ip) {
  const now = Date.now();
  const list = (ipHits.get(ip) || []).filter((t) => now - t < RATE_WINDOW_MS);
  if (list.length >= RATE_MAX_REQ) return false;
  list.push(now);
  ipHits.set(ip, list);
  if (ipHits.size > 2000) {
    for (const [k, v] of ipHits) {
      if (!v.some((t) => now - t < RATE_WINDOW_MS)) ipHits.delete(k);
    }
  }
  return true;
}

function toBase64(bytes) {
  let bin = '';
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(bin);
}

async function ghFetch(env, path, init = {}) {
  const res = await fetch(`https://api.github.com${path}`, {
    ...init,
    headers: {
      Accept: 'application/vnd.github+json',
      Authorization: `Bearer ${String(env.GITHUB_TOKEN || '').trim()}`,
      'User-Agent': 'ErdtreeTower-Feedback-Worker/1.0',
      'X-GitHub-Api-Version': '2022-11-28',
      ...(init.headers || {}),
    },
  });
  return res;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);

    if (request.method === 'GET' && (url.pathname === '/' || url.pathname === '/health')) {
      return json({ ok: true, service: 'erdtree-tower-feedback' });
    }

    if (request.method !== 'POST' || (url.pathname !== '/submit' && url.pathname !== '/')) {
      return json({ ok: false, error: 'Not Found' }, 404);
    }

    if (!env.GITHUB_TOKEN || !env.GITHUB_OWNER || !env.GITHUB_REPO) {
      return json({ ok: false, error: '服务端未完成 GitHub 配置' }, 500);
    }

    const ip = request.headers.get('CF-Connecting-IP') || 'unknown';
    if (!checkRateLimit(ip)) {
      return json({ ok: false, error: '提交过于频繁，请稍后再试' }, 429);
    }

    let description = '';
    let qq = '';
    let version = 'unknown';
    let envInfo = '';
    let crashPreview = '';
    let bundleBytes = null;
    let issueNumber = 0;

    const parseIssueNum = (raw) => {
      const m = String(raw || '').trim().replace(/^#/, '').match(/^(\d{1,6})$/);
      const n = m ? Number(m[1]) : 0;
      return Number.isInteger(n) && n > 0 ? n : 0;
    };

    const ct = (request.headers.get('Content-Type') || '').toLowerCase();
    if (ct.includes('application/json')) {
      let data;
      try {
        data = await request.json();
      } catch {
        return json({ ok: false, error: 'JSON 请求格式无效' }, 400);
      }
      description = redact(String((data && data.description) || '').trim()).slice(0, MAX_DESC_LEN);
      qq = String((data && data.qq) || '').trim().replace(/[^\w@.+ -]/g, '').slice(0, MAX_QQ_LEN);
      version = String((data && data.version) || 'unknown').trim().slice(0, 80);
      envInfo = redact(String((data && data.env) || '').trim()).slice(0, 2000);
      crashPreview = redact(String((data && data.crashTrace) || '').trim()).slice(0, MAX_TEXT_LEN);
      issueNumber = parseIssueNum(data && data.issueNumber);
      const b64 = String((data && data.bundleBase64) || '').trim();
      if (b64.length > 0) {
        if (b64.length > Math.ceil(MAX_ZIP_BYTES * 1.4)) {
          return json({ ok: false, error: '日志包超过 4 MB 上限，请改为本地导出后手动发送' }, 413);
        }
        try {
          const bin = atob(b64);
          bundleBytes = new Uint8Array(bin.length);
          for (let i = 0; i < bin.length; i++) bundleBytes[i] = bin.charCodeAt(i);
        } catch {
          return json({ ok: false, error: '附件编码无效' }, 400);
        }
      }
    } else {
      let form;
      try {
        form = await request.formData();
      } catch {
        return json({ ok: false, error: '请求格式无效' }, 400);
      }
      description = redact(String(form.get('description') || '').trim()).slice(0, MAX_DESC_LEN);
      qq = String(form.get('qq') || '').trim().replace(/[^\w@.+ -]/g, '').slice(0, MAX_QQ_LEN);
      version = String(form.get('version') || 'unknown').trim().slice(0, 80);
      envInfo = redact(String(form.get('env') || '').trim()).slice(0, 2000);
      crashPreview = redact(String(form.get('crashTrace') || '').trim()).slice(0, MAX_TEXT_LEN);
      issueNumber = parseIssueNum(form.get('issueNumber'));
      const bundle = form.get('bundle');
      if (bundle && typeof bundle.arrayBuffer === 'function' && bundle.size > 0) {
        if (bundle.size > MAX_ZIP_BYTES) {
          return json({ ok: false, error: '日志包超过 4 MB 上限，请改为本地导出后手动发送' }, 413);
        }
        bundleBytes = new Uint8Array(await bundle.arrayBuffer());
      }
    }

    if (issueNumber > 0) {
      if (!description) description = '联机队友补充日志';
    } else if (description.length < 4) {
      return json({ ok: false, error: '请填写至少 4 个字的具体问题描述' }, 400);
    }

    const owner = env.GITHUB_OWNER;
    const repo = env.GITHUB_REPO;
    const branch = env.GITHUB_BRANCH || 'main';
    const now = new Date();
    const ym = `${now.getUTCFullYear()}-${String(now.getUTCMonth() + 1).padStart(2, '0')}`;
    const stamp = now.toISOString().replace(/[-:T.Z]/g, '').slice(0, 14);
    const rand = crypto.randomUUID().slice(0, 6);

    let bundleLink = '';
    let bundleSizeKb = 0;

    if (bundleBytes && bundleBytes.length > 0) {
      if (bundleBytes.length > MAX_ZIP_BYTES) {
        return json({ ok: false, error: '日志包超过 4 MB 上限，请改为本地导出后手动发送' }, 413);
      }
      // 校验 ZIP 魔数 PK\x03\x04
      if (bundleBytes.length < 4 || bundleBytes[0] !== 0x50 || bundleBytes[1] !== 0x4b) {
        return json({ ok: false, error: '附件不是有效的 ZIP 文件' }, 400);
      }
      bundleSizeKb = Math.max(1, Math.round(bundleBytes.length / 1024));
      const repoPath = `uploads/${ym}/feedback-${stamp}-${rand}.zip`;
      const putRes = await ghFetch(env, `/repos/${owner}/${repo}/contents/${repoPath}`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          message: `feedback: upload log bundle ${stamp}-${rand}`,
          content: toBase64(bundleBytes),
          branch,
        }),
      });
      if (!putRes.ok) {
        const detail = await putRes.text().catch(() => '');
        return json({ ok: false, error: `日志包存储失败 (${putRes.status})`, detail: detail.slice(0, 200) }, 502);
      }
      const putData = await putRes.json();
      bundleLink = (putData.content && putData.content.html_url) ||
        `https://github.com/${owner}/${repo}/blob/${branch}/${repoPath}`;
    }

    const firstLine = description.split(/\r?\n/)[0].trim().slice(0, 48);
    const issueTitle = `[${version}] ${firstLine || '玩家问题反馈'}`;

    const sections = [
      issueNumber > 0 ? `### 补充日志（关联 #${issueNumber}）` : '### 问题描述',
      description,
      '',
      '### 联系与环境',
      `- **QQ 联系方式**：${qq ? `\`${qq}\`` : '未填写'}`,
      `- **版本**：\`${version}\``,
    ];
    if (envInfo) {
      sections.push('', '```text', envInfo, '```');
    }
    if (bundleLink) {
      sections.push('', '### 脱敏日志包', `- [下载日志包 (${bundleSizeKb} KB)](${bundleLink})`);
    } else {
      sections.push('', '### 脱敏日志包', '- 本次提交未附带游戏日志包');
    }
    if (crashPreview) {
      sections.push(
        '',
        '<details><summary>崩溃栈摘要（crash-trace.txt）</summary>',
        '',
        '```text',
        crashPreview,
        '```',
        '</details>',
      );
    }

    if (issueNumber > 0) {
      const commentRes = await ghFetch(env, `/repos/${owner}/${repo}/issues/${issueNumber}/comments`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          body: sections.join('\n'),
        }),
      });
      if (commentRes.status === 404) {
        return json({ ok: false, error: `找不到编号 #${issueNumber} 对应的反馈，请核对编号后重试` }, 404);
      }
      if (!commentRes.ok) {
        const detail = await commentRes.text().catch(() => '');
        return json({ ok: false, error: `补充日志失败 (${commentRes.status})`, detail: detail.slice(0, 200) }, 502);
      }
      return json({
        ok: true,
        id: `#${issueNumber}`,
        appended: true,
      });
    }

    const labels = ['feedback'];
    if (crashPreview) labels.push('crash');

    const issueRes = await ghFetch(env, `/repos/${owner}/${repo}/issues`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        title: issueTitle,
        body: sections.join('\n'),
        labels,
      }),
    });

    if (!issueRes.ok) {
      const detail = await issueRes.text().catch(() => '');
      return json({ ok: false, error: `创建反馈工单失败 (${issueRes.status})`, detail: detail.slice(0, 200) }, 502);
    }

    const issue = await issueRes.json();
    return json({
      ok: true,
      id: `#${issue.number}`,
      appended: false,
    });
  },
};
