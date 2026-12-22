# 玩家问题反馈中转 Worker 部署说明

玩家在启动器内填写「问题描述 + QQ（可选）」后点击一键提交，启动器把脱敏日志包和表单发到本 Worker；Worker 用保存在 Cloudflare 加密环境变量里的 Token 自动写入你的 **私有 GitHub 仓库 Issue**，玩家全程无需 GitHub 账号、无需登录、也看不到其他玩家的 QQ 与日志。

## 3 分钟部署步骤

1. **在 GitHub 新建一个私有仓库（Private）**
   - 例如：`tamikip/erdtree-tower-feedback`（勾选 Initialize with a README，确保有 `main` 分支）。
2. **创建最小权限 Fine-grained Token**
   - 打开 GitHub → Settings → Developer settings → Personal access tokens → Fine-grained tokens → Generate new token。
   - **Repository access**：仅选 `Only select repositories` → 选中 `erdtree-tower-feedback`。
   - **Permissions**：
     - `Contents`：`Read and write`（用于上传 `uploads/YYYY-MM/*.zip`）
     - `Issues`：`Read and write`（用于创建反馈工单）
   - 复制生成的 Token。
3. **部署到 Cloudflare Workers**
   - 方式 A（网页粘贴，最省事）：在 Cloudflare Dashboard → Workers & Pages → Create Worker → 把 `worker.js` 贴进去部署 → 在 Settings → Variables and Secrets 里新增：
     - 变量 `GITHUB_OWNER` = 你的 GitHub 用户名（如 `tamikip`）
     - 变量 `GITHUB_REPO` = 私有仓库名（如 `erdtree-tower-feedback`）
     - 变量 `GITHUB_BRANCH` = `main`
     - **Secret（加密）** `GITHUB_TOKEN` = 刚才生成的 Token
   - 方式 B（CLI）：
     ```bash
     npx wrangler secret put GITHUB_TOKEN
     npx wrangler deploy
     ```
4. **绑定自定义域名（推荐，国内直连稳定）**
   - 在 Worker → Settings → Domains & Routes 里添加一个自定义子域名，例如 `feedback.paper2gal.com`。
5. **把地址填入启动器的 `launcher/sources.json`**（无需重新编译启动器）：
   ```json
   {
     "_说明": "GitHub 和 GitCode 使用项目发行版。",
     "feedbackUrl": "https://feedback.paper2gal.com/submit"
   }
   ```
   本地测试时也可直接设置环境变量 `ERDTREE_TOWER_FEEDBACK_URL=https://feedback.paper2gal.com/submit`。
