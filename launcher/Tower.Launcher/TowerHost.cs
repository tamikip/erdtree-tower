using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using Microsoft.Win32;
using Tower.Update;

namespace Tower.Launcher
{
    /// <summary>
    /// 页面指令的实现：安装/更新（Tower.Update，只下载内容有变化的文件）、启动游戏（Start-Tower.ps1）、设置与本地功能。
    /// 页面里只有一个“游戏”：tower，也就是启动器所在文件夹里的模组。除下载线程报进度外，都在界面线程上运行。
    /// </summary>
    sealed class TowerHost : IDisposable
    {
        const string Game = "tower";
        const string Repo = "https://github.com/tamikip/erdtree-tower";

        readonly LauncherPaths paths;
        readonly MainForm form;
        readonly HostSettings settings;
        readonly HttpClient http;
        readonly Plugins plugins;
        readonly Workshop workshop;
        readonly HttpClient workshopHttp;
        List<Workshop.ModInfo> workshopMods = new List<Workshop.ModInfo>();
        bool workshopLoading;
        string? workshopBusyRepo;
        MultiSource source;

        ReleaseManifest? latest;
        string updateStatus = "尚未检查";
        bool checking, launching;
        LaunchProgress? launchProgress;
        bool historyLoading;
        (int Id, DateTime Started)? launchWorker;
        CancellationTokenSource? running;
        bool pausing, lastVerify;
        string? lastTargetTag;
        /// <summary>这一轮下载（含暂停后继续、失败后重试）的总字节数：已经下好的部分算作完成，进度不会倒退</summary>
        long sessionTotal = -1;
        volatile bool installing;
        /// <summary>界面文件更新后会重新加载页面，完成提示留到页面重新就绪时再显示</summary>
        (string text, int? ms, bool restart)? pendingToast;

        public bool Installing => installing;

        public TowerHost(LauncherPaths paths, MainForm form)
        {
            this.paths = paths;
            this.form = form;
            settings = HostSettings.Load(paths.SettingsFile);
            if (!string.Equals(settings.ExpansionRoot, paths.InstallDir, StringComparison.OrdinalIgnoreCase))
            {
                settings.ExpansionId = "";
                settings.PreviousProfile = "";
            }
            if (settings.PreviousProfile != "none") settings.PreviousProfile = "auto";
            settings.ExpansionId = Expansion.MainProfile(settings.ExpansionId);
            settings.ExpansionRoot = paths.InstallDir;
            UpdateLauncherLanguage();
            settings.Network = NetworkProfile.Detect(GameDir());
            // 跳转由 HttpReleaseSource 自己跟，保证每一跳都带 Range
            http = new HttpClient(new HttpClientHandler { AllowAutoRedirect = false }) { Timeout = TimeSpan.FromMinutes(5) };
            http.DefaultRequestHeaders.UserAgent.ParseAdd($"ErdtreeTowerLauncher/{typeof(TowerHost).Assembly.GetName().Version}");
            plugins = new Plugins(paths.InstallDir);
            workshop = new Workshop(paths.InstallDir);
            workshopHttp = new HttpClient { Timeout = TimeSpan.FromMinutes(3) };
            workshopHttp.DefaultRequestHeaders.UserAgent.ParseAdd($"ErdtreeTowerLauncher/{typeof(TowerHost).Assembly.GetName().Version}");
            source = CreateSource();
            if (!GameRunning()) Expansion.SyncCoreRuntime(paths.InstallDir, Log.Write);
        }

        /// <summary>
        /// 下载线路：GitCode 与 GitHub Release，按设置决定谁优先，另一条兜底。
        /// 环境变量 ERDTREE_TOWER_UPDATE_SOURCE 可改成只用某个网址或本地目录（发版前自测用）。
        /// </summary>
        public void RestoreWindowSize() => form.SetLauncherSize(settings.WindowSize);

        MultiSource CreateSource()
        {
            var custom = Environment.GetEnvironmentVariable("ERDTREE_TOWER_UPDATE_SOURCE");
            if (!string.IsNullOrWhiteSpace(custom))
            {
                Log.Write("更新源：" + custom);
                IReleaseSource only = Directory.Exists(custom) ? new DirectoryReleaseSource(custom!) { Beta = settings.Beta } : new HttpReleaseSource(http, custom!) { Beta = settings.Beta };
                return new MultiSource(new[] { new KeyValuePair<string, IReleaseSource>("自定义", only) });
            }
            // 选了抢先测试版：每条线路的“最新”同时看 download/beta/ 指针，测试版更新时才用
            var github = HttpReleaseSource.GitHub(http, "tamikip", "erdtree-tower"); github.Beta = settings.Beta;
            var gitcode = HttpReleaseSource.GitCode(http, "tamikip", "erdtree-tower"); gitcode.Beta = settings.Beta;
            var lines = new List<KeyValuePair<string, IReleaseSource>> { new KeyValuePair<string, IReleaseSource>("GitHub", github) };
            lines.Insert(settings.Route == HostSettings.GitCodeFirst ? 0 : lines.Count,
                new KeyValuePair<string, IReleaseSource>("GitCode", gitcode));
            return new MultiSource(lines) { PreferFastest = settings.Route == HostSettings.Auto };
        }

        public void Dispose()
        {
            inheritanceAnswer?.TrySetResult("cancel");
            running?.Cancel();
            packDownloadCts?.Cancel();
            CloseLobby();
            http.Dispose();
        }

        // ---------------- 页面 → 宿主 ----------------

        public void Handle(string json)
        {
            string type, action;
            JsonElement payload;
            try
            {
                using var document = JsonDocument.Parse(json);
                var root = document.RootElement;
                type = Text(root, "type");
                action = Text(root, "action");
                payload = root.ValueKind == JsonValueKind.Object && root.TryGetProperty("payload", out var p) ? p.Clone() : default;
            }
            catch (JsonException) { return; }
            try { Dispatch(type, action, payload); }
            catch (Exception e)
            {
                Log.Write($"处理 {type}.{action} 出错：{e}");
                Toast("出错了：" + e.Message, "error", 6000);
            }
        }

        void Dispatch(string type, string action, JsonElement payload)
        {
            switch (type + "." + action)
            {
                case "window.minimize": form.WindowState = FormWindowState.Minimized; break;
                case "window.close": case "app.quit": form.Close(); break;
                case "window.startDrag": form.StartDrag(); break;
                case "app.queryHost": form.Post("app", "hostTakeover", new { download = true }); break;
                case "app.checkUpdate": _ = CheckAsync(true); break;
                case "game.queryStatus": PushStatus(); PushExpansion(); break;
                case "expansion.list": PushExpansion(); break;
                case "expansion.select": _ = SelectExpansionAsync(Text(payload,"id")); break;
                case "expansion.convert": _ = ConvertExpansionAsync(Text(payload,"id")); break;
                case "expansion.download": _ = DownloadExpansionAsync(Text(payload,"id")); break;
                case "expansion.cancel": CancelExpansionDownload(); break;
                case "expansion.open": OpenFolder(Directory.CreateDirectory(Path.Combine(paths.InstallDir,"expansions")).FullName); break;
                case "game.download": _ = UpdateAsync(false); break;
                case "game.resume": _ = UpdateAsync(lastVerify, lastTargetTag, true); break;
                case "game.pause": Stop(true); break;
                case "game.cancel": Stop(false); break;
                case "game.inheritance":
                    if (inheritanceAnswer != null && Text(payload, "request") == inheritanceRequest) {
                        var answer = Text(payload, "answer");
                        if (answer == "visible") inheritanceVisible = true;
                        else inheritanceAnswer.TrySetResult(answer);
                    }
                    break;
                case "game.launch": _ = LaunchAsync(reopen: Flag(payload,"reopen")); break;
                case "lobby.list": _ = LobbyListAsync(Text(payload, "query")); break;
                case "lobby.host": _ = LobbyHostAsync(payload); break;
                case "lobby.join": _ = LobbyJoinAsync(payload); break;
                case "lobby.quick": _ = LobbyConnectAsync(null, "", "", true); break;
                case "lobby.code": _ = LobbyConnectAsync(null, Text(payload, "code"), "", false); break;
                case "lobby.close": CloseLobby(); break;
                case "workshop.list": _ = WorkshopListAsync(Text(payload, "query")); break;
                case "workshop.install": _ = WorkshopInstallAsync(Text(payload, "repo")); break;
                case "workshop.uninstall": WorkshopUninstall(Text(payload, "repo")); break;
                case "workshop.open": OpenUrl(Text(payload, "url")); break;
                case "game.locate": OpenFolder(paths.InstallDir); break;
                case "settings.change":
                    Change(Text(payload, "key"), payload.ValueKind == JsonValueKind.Object && payload.TryGetProperty("value", out var value) ? value : default);
                    break;
                case "settings.action":
                    Run(Text(payload, "name"), payload.ValueKind == JsonValueKind.Object && payload.TryGetProperty("payload", out var data) ? data : default);
                    break;
                case "shell.openExternal": OpenUrl(Text(payload, "url")); break;
            }
        }

        static string Text(JsonElement element, string name) =>
            element.ValueKind == JsonValueKind.Object && element.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() ?? "" : "";

        static bool Flag(JsonElement element, string name) =>
            element.ValueKind == JsonValueKind.Object && element.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.True;

        void Change(string key, JsonElement value)
        {
            // 调试与改键写进模组目录的 tower-options.ini（游戏读它），不进启动器自己的设置
            if (key.StartsWith("ersc.", StringComparison.Ordinal))
            {
                ChangeSeamless(key.Substring(5), value);
                return;
            }
            if (key == "debug" || key == "dlc" || key == "renderer" || key == "prompts" || key == "language" || key == "wipeout" || key.StartsWith("key.", StringComparison.Ordinal))
            {
                ChangeOption(key, value);
                return;
            }
            switch (key)
            {
                case "launcherLanguage":
                    var choice = value.ValueKind == JsonValueKind.String ? value.GetString() : null;
                    if (choice != "English" && choice != "简体中文" && choice != "繁體中文" && choice != "自动 / Auto") return;
                    settings.LauncherLanguage = choice!;
                    UpdateLauncherLanguage();
                    PushExpansion();
                    break;
                case "network":
                    PushStatus();
                    return;
                case "loader":
                    settings.Loader = value.ValueKind == JsonValueKind.String && value.GetString() == HostSettings.Yafsml ? HostSettings.Yafsml : HostSettings.Me3;
                    settings.Save(paths.SettingsFile);
                    PushStatus();
                    return;
                case "mode":
                    settings.Mode = HostSettings.Seamless;
                    settings.Save(paths.SettingsFile);
                    PushStatus();  // 首页主按钮下面的模式提示跟着变
                    return;
                case "windowSize":
                    settings.WindowSize = LauncherWindowSize.Normalize(value.ValueKind == JsonValueKind.String ? value.GetString() : null);
                    form.SetLauncherSize(settings.WindowSize);
                    break;
                case "autoCheck": settings.AutoCheck = value.ValueKind == JsonValueKind.True; break;
                case "autoCleanDumps": settings.AutoCleanDumps = value.ValueKind == JsonValueKind.True; break;
                case "closeExit": settings.CloseExit = value.ValueKind == JsonValueKind.True; break;
                case "channel":
                    var beta = (value.ValueKind == JsonValueKind.String ? value.GetString() : null) == "抢先测试版";
                    if (beta == settings.Beta) return;
                    if (beta && MessageBox.Show(form,
                        LauncherLanguage.Pick("抢先测试版会比正式版更早拿到新内容，但 bug 较多，可能闪退、卡关或损坏旅程进度。\n\n· 请先备份存档；\n· 联机时全队需要使用同一个版本；\n· 遇到问题请附上日志反馈。\n\n切换后点「检查更新」即可更新到测试版。确定切换到抢先测试版吗？",
                            "搶先測試版會比正式版更早拿到新內容，但 bug 較多，可能閃退、卡關或損壞旅程進度。\n\n· 請先備份存檔；\n· 聯機時全隊需要使用同一個版本；\n· 遇到問題請附上日誌回饋。\n\n切換後點「檢查更新」即可更新到測試版。確定切換到搶先測試版嗎？",
                            "The early-access beta gets new content before the stable release but has more bugs: crashes, soft locks or broken journey progress are possible.\n\n· Back up your saves first.\n· Everyone in a co-op party must use the same version.\n· Please attach logs when reporting problems.\n\nAfter switching, click Check for updates to get the beta. Switch to the early-access beta?"),
                        LauncherLanguage.Pick("切换到抢先测试版", "切換到搶先測試版", "Switch to early-access beta"), MessageBoxButtons.YesNo, MessageBoxIcon.Warning, MessageBoxDefaultButton.Button2) != DialogResult.Yes)
                    { PushValues(InstallState.Load(paths.InstallDir)); return; }
                    settings.Channel = beta ? Channels.Beta : Channels.Stable;
                    settings.Save(paths.SettingsFile);
                    source = CreateSource();
                    latest = null;
                    PushStatus();
                    if (beta) _ = CheckAsync(true); else _ = OfferStableAsync();
                    return;
                case "route":
                    var route = value.ValueKind == JsonValueKind.String ? value.GetString() : null;
                    settings.Route = route == "GitCode" ? HostSettings.GitCodeFirst : route == "GitHub" ? HostSettings.GitHubFirst : HostSettings.Auto;
                    source = CreateSource();
                    break;
                default: return;
            }
            settings.Save(paths.SettingsFile);
        }

        string OptionsFile => Path.Combine(paths.InstallDir, TowerOptions.FileName);

        void UpdateLauncherLanguage()
        {
            var choice = settings.LauncherLanguage;
            if (choice == "自动 / Auto")
            {
                var options = TowerOptions.Read(OptionsFile);
                choice = options.TryGetValue("language", out var configured) && configured != "auto"
                    ? configured : System.Globalization.CultureInfo.CurrentUICulture.Name;
            }
            LauncherLanguage.Select(choice);
            form.Text = MainForm.Title;
        }

        // ---------------- 无缝联机 ----------------

        SeamlessSettings? Seamless() => SeamlessSettings.ForPackage(paths.InstallDir);

        (string path, long size, DateTime time, string label)? versionCache;

        /// <summary>版本要算 ersc.dll 的哈希：文件没变就用上次的结果</summary>
        string SeamlessLabel(SeamlessSettings? seamless)
        {
            if (seamless == null) return "先在「游戏」里设置游戏目录";
            var info = new FileInfo(seamless.Dll);
            if (info.Exists && versionCache is { } cache && cache.path == info.FullName && cache.size == info.Length && cache.time == info.LastWriteTimeUtc) return cache.label;
            string label;
            try { label = seamless.Version().Label; }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { label = "读取失败：" + e.Message; }
            if (info.Exists) versionCache = (info.FullName, info.Length, info.LastWriteTimeUtc, label);
            return label;
        }

        void ChangeSeamless(string key, JsonElement value)
        {
            if (key == SeamlessSettings.Password) { Toast("连接配置由联机大厅自动管理，请通过房间列表或房间码加入", "info"); return; }
            var seamless = Seamless();
            if (seamless == null) { Toast("先在「游戏」里设置游戏目录", "warn"); return; }
            var text = value.ValueKind switch
            {
                JsonValueKind.True => "1",
                JsonValueKind.False => "0",
                JsonValueKind.String => value.GetString() ?? "",
                _ => value.ToString(),
            };
            try
            {
                seamless.Write(key, text);
                Log.Write($"无缝联机设置：{key}{(key == SeamlessSettings.Password ? "（已修改）" : " = " + text)}");
                Toast(key == SeamlessSettings.Password ? "联机密码已保存，和队友填同一个" : "已保存" + (GameRunning() ? "，下次启动游戏生效" : ""), "success");
            }
            catch (Exception e) when (e is InvalidOperationException || e is IOException || e is UnauthorizedAccessException)
            {
                Toast(e.Message, "error", 6000);
            }
            PushValues(InstallState.Load(paths.InstallDir));
        }

        void AddSeamlessValues(Dictionary<string, object?> values)
        {
            var seamless = Seamless();
            values["erscInfo"] = SeamlessLabel(seamless);
            Dictionary<string, string> ini;
            try { ini = seamless?.Read() ?? new Dictionary<string, string>(); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException || e is InvalidOperationException || e is FormatException)
            {
                Log.Write("读取 ersc_settings.ini 失败：" + e.Message);
                ini = new Dictionary<string, string>();
            }
            foreach (var key in SeamlessSettings.Switches) values["ersc." + key] = ini.TryGetValue(key, out var on) && on == "1";
            foreach (var key in SeamlessSettings.Scalings) values["ersc." + key] = ini.TryGetValue(key, out var percent) ? percent : "（无此项）";
        }

        // ---------------- 额外 DLL 插件 ----------------

        void AddPlugins(bool folder)
        {
            var answer = MessageBox.Show(form, LauncherLanguage.Pick("插件是第三方程序，会随游戏一起运行，可以做任何事。\n只添加你信任的来源；插件和无缝联机、爬塔之间的兼容性也无法保证。\n\n继续添加？", "外掛是第三方程式，會隨遊戲一起執行，可以做任何事。\n只新增你信任的來源；外掛和無縫聯機、爬塔之間的相容性也無法保證。\n\n繼續新增？", "Plugins run third-party code with the game. Add only trusted plugins. Compatibility with the tower and Seamless Co-op is not guaranteed. Continue?"),
                MainForm.Title, MessageBoxButtons.YesNo, MessageBoxIcon.Warning);
            if (answer != DialogResult.Yes) return;
            var added = new List<string>();
            try
            {
                if (folder)
                {
                    using var dialog = new FolderBrowserDialog { Description = LauncherLanguage.Pick("选择插件自己的文件夹（顶层要有 .dll）", "選擇外掛自己的資料夾（頂層要有 .dll）", "Select the plugin folder containing a top-level .dll"), ShowNewFolderButton = false };
                    if (dialog.ShowDialog(form) != DialogResult.OK) return;
                    added.AddRange(plugins.AddFolder(dialog.SelectedPath));
                }
                else
                {
                    using var dialog = new OpenFileDialog { Title = LauncherLanguage.Pick("选择插件 DLL", "選擇外掛 DLL", "Select plugin DLL"), Filter = LauncherLanguage.Pick("DLL 插件 (*.dll)|*.dll", "DLL 外掛 (*.dll)|*.dll", "DLL plugins (*.dll)|*.dll"), Multiselect = true };
                    if (dialog.ShowDialog(form) != DialogResult.OK) return;
                    foreach (var file in dialog.FileNames) added.Add(plugins.AddDll(file));
                }
            }
            catch (Exception e) when (e is InvalidOperationException || e is IOException || e is UnauthorizedAccessException)
            {
                Toast("添加插件失败：" + e.Message, "error", 6000);
            }
            if (added.Count > 0)
            {
                Log.Write("添加插件：" + string.Join(", ", added));
                PluginsChanged($"已添加 {added.Count} 个插件" + (added.Count > 1 ? "；文件夹里的辅助 DLL 不需要加载的话，在列表里关掉" : ""));
            }
            else PluginsChanged(null);
        }

        void RemovePlugin(string path)
        {
            if (path.Length == 0) return;
            if (MessageBox.Show(form, LauncherLanguage.Pick($"移除插件 {path}？\n复制进模组 plugins 文件夹的文件也会删除。", $"移除外掛 {path}？\n複製進模組 plugins 資料夾的檔案也會刪除。", $"Remove {path}? The copy in the mod's plugins folder will also be deleted."), MainForm.Title, MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
            try { plugins.Remove(path); }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { Toast("移除失败（游戏还在运行？）：" + e.Message, "error", 6000); }
            PluginsChanged("已移除");
        }

        void PluginsChanged(string? message)
        {
            PushValues(InstallState.Load(paths.InstallDir));
            if (message != null) Toast(message + (GameRunning() ? "，下次启动游戏生效" : ""), "success");
            else if (GameRunning()) Toast("下次启动游戏生效", "info");
        }

        void PushWorkshop(string? error = null)
        {
            form.Post("workshop", "state", new
            {
                topic = Workshop.Topic,
                manifest = Workshop.ManifestFile,
                loading = workshopLoading,
                busyRepo = workshopBusyRepo ?? "",
                error = error ?? "",
                mods = workshopMods.Select(m => new
                {
                    repo = m.Repo,
                    modId = m.ModId,
                    name = m.Name,
                    description = m.Description,
                    author = m.Author,
                    stars = m.Stars,
                    version = m.Version,
                    scope = m.Scope,
                    apiVersion = m.ApiVersion,
                    htmlUrl = m.HtmlUrl,
                    downloadUrl = m.DownloadUrl,
                    iconUrl = m.IconUrl,
                    assetName = m.AssetName,
                    hasManifest = m.HasManifest,
                    installed = m.Installed,
                    installedVersion = m.InstalledVersion,
                    updateAvailable = m.UpdateAvailable,
                }).ToList(),
            });
        }

        async Task WorkshopListAsync(string query)
        {
            if (workshopLoading) return;
            workshopLoading = true;
            PushWorkshop();
            try
            {
                workshopMods = await workshop.FetchAsync(workshopHttp, query, CancellationToken.None);
                try { if (workshop.CacheMetadata(workshopMods)) PushValues(InstallState.Load(paths.InstallDir)); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { Log.Write("工坊名称缓存失败：" + e.Message); }
                workshopLoading = false;
                PushWorkshop();
            }
            catch (Exception e)
            {
                workshopLoading = false;
                PushWorkshop(Describe(e));
            }
        }

        async Task WorkshopInstallAsync(string repo)
        {
            if (workshopBusyRepo != null) return;
            var mod = workshopMods.FirstOrDefault(m => m.Repo.Equals(repo, StringComparison.OrdinalIgnoreCase));
            if (mod == null) return;
            var answer = MessageBox.Show(form,
                LauncherLanguage.Pick(
                    $"即将从创意工坊安装第三方扩展「{mod.Name}」（{mod.Repo}）。\n扩展 DLL 会随游戏一起运行，请确认你信任该作者。\n\n继续安装？",
                    $"即將從創意工坊安裝第三方擴展「{mod.Name}」（{mod.Repo}）。\n擴展 DLL 會隨遊戲一起執行，請確認你信任該作者。\n\n繼續安裝？",
                    $"Install third-party workshop mod \"{mod.Name}\" ({mod.Repo})?\nExtension DLLs run with the game. Continue?"),
                MainForm.Title, MessageBoxButtons.YesNo, MessageBoxIcon.Warning);
            if (answer != DialogResult.Yes) return;
            workshopBusyRepo = mod.Repo;
            PushWorkshop();
            try
            {
                var added = await workshop.InstallAsync(workshopHttp, mod, CancellationToken.None);
                mod.Installed = true;
                mod.InstalledVersion = mod.Version;
                mod.UpdateAvailable = false;
                mod.InstalledPaths = added;
                workshopBusyRepo = null;
                PluginsChanged($"已从创意工坊安装「{mod.Name}」（{added.Count} 个 DLL）");
                PushWorkshop();
            }
            catch (Exception e)
            {
                workshopBusyRepo = null;
                PushWorkshop(Describe(e));
            }
        }

        void WorkshopUninstall(string repo)
        {
            if (workshopBusyRepo != null) return;
            var mod = workshopMods.FirstOrDefault(m => m.Repo.Equals(repo, StringComparison.OrdinalIgnoreCase));
            var label = mod?.Name ?? repo;
            if (MessageBox.Show(form,
                LauncherLanguage.Pick($"卸载创意工坊扩展「{label}」？\n复制进 plugins 文件夹的相关文件也会删除。", $"卸載創意工坊擴展「{label}」？\n複製進 plugins 資料夾的相關檔案也會刪除。", $"Uninstall workshop mod \"{label}\"? Files in plugins/ will be removed."),
                MainForm.Title, MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
            try
            {
                workshop.Uninstall(repo);
                if (mod != null)
                {
                    mod.Installed = false;
                    mod.InstalledVersion = "";
                    mod.UpdateAvailable = false;
                    mod.InstalledPaths.Clear();
                }
                PluginsChanged($"已卸载「{label}」");
                PushWorkshop();
            }
            catch (Exception e)
            {
                PushWorkshop(Describe(e));
            }
        }

        void ChangeOption(string key, JsonElement value)
        {
            var hotkey = TowerOptions.Hotkeys.FirstOrDefault(h => "key." + h.Id == key);
            if (key != "debug" && key != "dlc" && key != "renderer" && key != "prompts" && key != "language" && key != "wipeout" && hotkey.Id == null) return;
            var label = value.ValueKind == JsonValueKind.String ? value.GetString() ?? "" : "";
            var text = (key == "debug" || key == "wipeout") ? (value.ValueKind == JsonValueKind.True ? "1" : "0")
                : key == "dlc" ? TowerOptions.DlcModes.FirstOrDefault(m => m.Label == label).Id ?? ""
                : key == "renderer" ? TowerOptions.Renderers.FirstOrDefault(m => m.Label == label).Id ?? ""
                : key == "prompts" ? TowerOptions.PromptModes.FirstOrDefault(m => m.Label == label).Id ?? ""
                : key == "language" ? TowerOptions.Languages.FirstOrDefault(m => m.Label == label).Id ?? ""
                : label;
            if (text.Length == 0) return;
            try
            {
                TowerOptions.Write(OptionsFile, key, text);
                if (key == "language") { UpdateLauncherLanguage(); PushExpansion(); }
                // 关调试时连旧的 tower-debug.enable 标记文件一起删，否则游戏里仍然算开着
                var flag = Path.Combine(paths.InstallDir, "tower-debug.enable");
                if (key == "debug" && text == "0" && File.Exists(flag)) File.Delete(flag);
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException)
            {
                Toast("保存启动参数失败：" + e.Message, "error", 6000);
                return;
            }
            if (hotkey.Id != null && text != "None")
            {
                // 两个功能绑同一个键时两个都会触发：提醒一下，但不拦（都清空不算）
                var values = TowerOptions.Read(OptionsFile);
                var clash = TowerOptions.Hotkeys.Where(h => h.Id != hotkey.Id && TowerOptions.Key(values, h.Id, h.Default).Equals(text, StringComparison.OrdinalIgnoreCase)).Select(h => h.Label).ToList();
                if (clash.Count > 0) Toast($"「{hotkey.Label}」和「{string.Join("」「", clash)}」都是 {text}，按一下会同时触发", "warn", 6000);
            }
            if (key == "dlc" && text != "full") Toast("已改为没有 DLC：单人不出 DLC 内容；联机时队伍里有人没有 DLC，整队都按没有 DLC 运行", "info", 6000);
            else if (GameRunning()) Toast("已保存，下次启动游戏生效", "info");
        }

        void Run(string name, JsonElement data = default)
        {
            switch (name)
            {
                case "addPluginDll": AddPlugins(false); break;
                case "addPluginFolder": AddPlugins(true); break;
                case "openPlugins": Directory.CreateDirectory(plugins.Dir); OpenFolder(plugins.Dir); break;
                case "togglePlugin":
                    plugins.SetEnabled(Text(data, "path"), data.ValueKind == JsonValueKind.Object && data.TryGetProperty("enabled", out var on) && on.ValueKind == JsonValueKind.True);
                    PluginsChanged(null);
                    break;
                case "removePlugin": RemovePlugin(Text(data, "path")); break;
                case "seamlessDownload": OpenUrl("https://www.nexusmods.com/eldenring/mods/510"); break;
                case "seamlessFolder":
                    if (Seamless() is { } folder && Directory.Exists(folder.Folder)) OpenFolder(folder.Folder);
                    else Toast("包内无缝组件缺失，请校验并修复文件", "warn");
                    break;
                case "seamlessIni":
                    if (Seamless() is { } ini && File.Exists(ini.IniFile)) OpenDocument(ini.IniFile, "https://www.nexusmods.com/eldenring/mods/510");
                    else Toast("没找到无缝联机的配置文件 ersc_settings.ini", "warn");
                    break;
                case "checkUpdate": _ = CheckAsync(true); break;
                case "switchStable": _ = SwitchToStableAsync(); break;
                case "verify": _ = UpdateAsync(true); break;
                case "scanMapSaves": ScanMapSaves(); break;
                case "repairMapSave": RepairMapSave(); break;
                case "repairMapSaveByPath": RepairMapSaveByPath(Text(data, "path")); break;
                case "undoMapSaveByPath": UndoMapSaveByPath(Text(data, "path")); break;
                case "openRecoveryBackup": OpenRecoveryBackup(); break;
                case "chooseGameDir": ChooseGameDir(); break;
                case "openGuide": OpenDocument(PackageDocument("安装教程.md", "安装教程.txt"), Repo + "#readme"); break;
                case "openWiki": OpenWiki(); break;
                case "openLicenses": OpenDocument(PackageDocument("THIRD_PARTY_NOTICES.md", "THIRD_PARTY_NOTICES.md"), Repo + "/tree/main/licenses"); break;
                case "openLogs": OpenLogs(); break;
                case "openModLogs": OpenModLogs(); break;
                case "exportFeedback": _ = ExportFeedbackAsync(); break;
                case "submitFeedback": _ = SubmitFeedbackAsync(data); break;
                case "openFeedbackFile": OpenFeedbackFile(Text(data, "path")); break;
                case "releaseHistory": _ = HistoryAsync(); break;
                case "switchVersion": _ = UpdateAsync(false, Text(data, "tag")); break;
                case "restartLauncher": Restart(); break;
                case "cleanPackCache": _ = CleanExpansionsAsync(true); break;
                case "cleanPackSources": _ = CleanExpansionsAsync(true, true); break;
                case "crashDumps": _ = CrashDumpsAsync(true); break;
                case "crashDumpsClean": _ = CleanCrashDumpsAsync(); break;
                case "crashDumpsFix": FixDumpType(); break;
                case "loaderThreadsFix": FixLoaderThreads(); break;
                case "loaderThreadsReset": ResetLoaderThreads(); break;
            }
        }

        // ---------------- 宿主 → 页面 ----------------

        public void PageReady()
        {
            inheritanceAnswer?.TrySetResult("cancel");
            form.Post("app", "hostTakeover", new { download = true });
            PushStatus();
            if (pendingToast is { } toast) { pendingToast = null; Done(toast.text, toast.ms, toast.restart); }
            PushLaunchProgress();
            if (settings.AutoCheck && latest == null) _ = CheckAsync(false);
            if (!dumpsChecked) { dumpsChecked = true; _ = CrashDumpsAsync(false); }
            if (!dedupeChecked) { dedupeChecked = true; _ = DedupeExpansionsOnStartupAsync(); }
        }

        /// <summary>页面提示；button/then 给提示加一个按钮，点了以 settings.action(then) 回到宿主</summary>
        public void Toast(string text, string kind = "info", int? ms = null, string? button = null, string? then = null) =>
            form.Post("app", "toast", new { text, kind, ms, button, then });

        void Done(string text, int? ms, bool restart)
        {
            if (restart) Toast(text, "success", 0, "立即重启", "restartLauncher");
            else Toast(text, "success", ms);
        }

        void PushStatus(bool announce = false)
        {
            var state = InstallState.Load(paths.InstallDir);
            var installed = IsInstalled(state);
            var updateTo = installed && latest != null && (state == null || latest.Version > state.Version) ? Label(latest) : null;
            var note = "统一入口 · 内置无缝联机";
            note += " · " + settings.Loader;
            form.Post("game", "status", new { game = Game, installed, version = PackageVersion(state), updateTo, note });
            PushValues(state);
            if (announce && latest != null) PushNotes(latest, updateTo != null && running == null && !launching);
        }

        void PushValues(InstallState? state)
        {
            var options = TowerOptions.Read(OptionsFile);
            var values = new Dictionary<string, object?>
            {
                ["debug"] = TowerOptions.Debug(options) || File.Exists(Path.Combine(paths.InstallDir, "tower-debug.enable")),
                ["dlc"] = TowerOptions.DlcLabel(options),
                ["prompts"] = TowerOptions.PromptLabel(options),
                ["renderer"] = TowerOptions.RendererLabel(options),
                ["wipeout"] = TowerOptions.Wipeout(options),
                ["language"] = TowerOptions.LanguageLabel(options),
                ["launcherLanguage"] = settings.LauncherLanguage,
                ["plugins"] = workshop.PluginList().Select(p => new { path = p.Path, name = p.Name, repo = p.Repo,
                    author = p.Author, version = p.Version, enabled = p.Enabled, exists = p.Exists }).ToList(),
                ["mode"] = settings.Mode == HostSettings.Seamless ? "无缝联机" : "单人",
                ["network"] = NetworkProfile.Label(settings.Network),
                ["loader"] = settings.Loader,
                ["route"] = settings.Route == HostSettings.GitCodeFirst ? "GitCode" : settings.Route == HostSettings.GitHubFirst ? "GitHub" : "自动",
                ["channel"] = settings.Beta ? "抢先测试版" : "正式版",
                ["autoCheck"] = settings.AutoCheck,
                ["autoCleanDumps"] = settings.AutoCleanDumps,
                ["closeExit"] = settings.CloseExit,
                ["windowSize"] = settings.WindowSize,
                ["gameDir"] = GameDir() ?? "（未设置：请选择共用的 Game 目录）",
                ["version"] = PackageVersion(state),
                ["launcherVersion"] = LauncherVersionLabel(state),
                ["updateStatus"] = updateStatus,
            };
            foreach (var (id, _, fallback) in TowerOptions.Hotkeys) values["key." + id] = TowerOptions.Key(options, id, fallback);
            AddSeamlessValues(values);
            form.Post("settings", "values", values);
        }

        /// <summary>页面从完整 Markdown 提取玩家更新要点。</summary>
        void PushNotes(ReleaseManifest release, bool offer)
        {
            form.Post("game", "news", new { game = Game, tab = "notice", notes = release.Notes, notesEn = release.NotesEn,
                version = Label(release), tag = release.Tag, offer });
        }

        void SetStatus(string text)
        {
            updateStatus = text;
            PushValues(InstallState.Load(paths.InstallDir));
        }

        void Progress(string kind, string phase, double? percent = null, long? total = null, double? speed = null, string? error = null, bool? paused = null)
        {
            var payload = new Dictionary<string, object?> { ["game"] = Game, ["kind"] = kind, ["phase"] = phase };
            if (percent != null) payload["percent"] = Math.Round(Math.Min(100, percent.Value), 1);
            if (total != null) payload["total"] = total;
            if (speed != null) payload["speed"] = Math.Round(speed.Value);
            if (error != null) payload["error"] = error;
            if (paused != null) payload["paused"] = paused;
            form.Post("game", "progress", payload);
        }

        bool IsInstalled(InstallState? state) => state != null || File.Exists(Path.Combine(paths.InstallDir, "Start-Tower.ps1"));

        static string PackageLabel(int build, string display, bool beta)
        {
            if (beta && (build == 141 || build == 142)) return "2.6.0 Beta 3";
            if (beta && (build == 138 || build == 139)) return "2.6.0 Beta 2";
            return Versions.PlayerLabel(display) + (beta ? " 抢先测试版" : "");
        }

        static string Label(ReleaseManifest release) => release.UpdateKind == "launcher" && release.LauncherVersion.Length > 0
            ? "启动器 " + release.LauncherVersion + (release.Beta ? " 抢先测试版" : "")
            : PackageLabel(release.Version, release.DisplayVersion, release.Beta);

        static string LauncherVersionLabel(InstallState? state)
        {
            var current = typeof(TowerHost).Assembly.GetName().Version?.ToString(3) ?? "未知";
            return !string.IsNullOrEmpty(state?.LauncherVersion) && state!.LauncherVersion != current
                ? current + "（已安装 " + state.LauncherVersion + "，重启生效）" : current;
        }
        static string Label(InstallState state) => PackageLabel(state.Version, state.DisplayVersion, state.Channel == Channels.Beta);
        string PackageVersion(InstallState? state) => state != null ? Label(state) : IsInstalled(state) ? "开发版（未发布）" : "未安装";

        // ---------------- 检查与安装更新 ----------------

        /// <summary>从抢先测试版切回正式版：装的测试版比正式版新时提示回退（走切换版本流程，保留启动器与存档，会先确认）</summary>
        async Task OfferStableAsync()
        {
            try
            {
                var state = InstallState.Load(paths.InstallDir);
                var lines = source;
                var stable = await lines.LatestAsync(CancellationToken.None);
                if (lines != source) return;
                latest = stable; PushStatus(announce: true);
                if (state != null && state.Channel == Channels.Beta && state.Version > stable.Version)
                    Toast($"已切回正式版通道。当前装的是测试版 {Label(state)}，比正式版 {Label(stable)} 新；需要的话可以退回正式版", "info", 0, "退回正式版", "switchStable");
                else Toast("已切回正式版通道", "success");
            }
            catch (Exception e) { Log.Write("切回正式版通道时检查失败：" + e); Toast("已切回正式版通道；检查正式版失败：" + Describe(e), "warn", 6000); }
        }

        async Task SwitchToStableAsync()
        {
            try
            {
                var stable = await source.LatestAsync(CancellationToken.None);
                if (stable.Beta) { Toast("请先在设置里把更新通道改回正式版", "warn"); return; }
                await UpdateAsync(false, stable.Tag);
            }
            catch (Exception e) { Log.Write("退回正式版失败：" + e); Toast("退回正式版失败：" + Describe(e), "error", 6000); }
        }

        async Task CheckAsync(bool user)
        {
            if (checking) return;
            var lines = source;
            checking = true;
            SetStatus("正在检查…");
            try
            {
                var release = await lines.LatestAsync(CancellationToken.None);
                if (lines != source) return;
                latest = release;
                var state = InstallState.Load(paths.InstallDir);
                var newer = state == null || latest.Version > state.Version;
                SetStatus(newer ? $"发现新版本 {Label(latest)}（{lines.Chosen}）" : $"已是最新版本（{Label(latest)} · {lines.Chosen}）");
                PushStatus(announce: true);
                if (user && !newer) Toast("已是最新版本", "success");
            }
            catch (Exception e)
            {
                Log.Write("检查更新失败：" + e);
                if (lines != source) return;
                SetStatus("检查失败：" + Describe(e));
                if (user) Toast("检查更新失败：" + Describe(e), "error", 6000);
            }
            finally
            {
                checking = false;
                if (lines != source && latest == null && settings.Channel == Channels.Beta) _ = CheckAsync(user);
            }
        }

        /// <summary>
        /// 安装、更新、校验修复都是同一件事：拿最新清单和本地文件逐个比哈希，只下载缺的和不一样的。
        /// verify 时不信任哈希缓存，每个文件都重算。暂停/取消即取消下载，已经下好并校验过的数据留在暂存区，继续时跳过。
        /// </summary>
        async Task UpdateAsync(bool verify, string? targetTag = null, bool resume = false)
        {
            if (combining != "") { Toast("请等待拓展包生成完成", "warn"); return; }
            if (running != null) return;
            if (launching || LocalAssetPreparationBusy()) { Toast("正在启动游戏或生成本地资源，完成后再更新", "warn"); return; }
            var kind = IsInstalled(InstallState.Load(paths.InstallDir)) ? "update" : "install";
            if (GameRunning())
            {
                Progress(kind, "failed", error: "请先退出艾尔登法环再更新（游戏正在使用模组文件）");
                return;
            }
            var installedState = InstallState.Load(paths.InstallDir);
            var switching = targetTag != null && !verify;
            if (!resume) sessionTotal = -1;
            if (verify && targetTag == null && installedState != null) targetTag = "v" + installedState.Version;
            var cancel = new CancellationTokenSource();
            running = cancel;
            pausing = false;
            lastVerify = verify;
            lastTargetTag = targetTag;
            try
            {
                Progress(kind, "verifying");
                // 这一轮固定用同一组线路：中途改设置不影响正在进行的下载
                var lines = source;
                var target = targetTag == null ? await lines.LatestAsync(cancel.Token) : await lines.VersionAsync(targetTag, cancel.Token);
                if (targetTag == null) latest = target;
                if (switching) {
                    if (installedState == null) throw new InvalidOperationException("请先安装完整整合包再切换版本");
                    if (target.UpdateKind != "package") throw new InvalidOperationException("这是仅更新启动器的发布，请选择完整整合包版本");
                    if (!resume && MessageBox.Show(form,
                        LauncherLanguage.Pick($"将模组切换到 {Label(target)}，保留当前启动器和个人存档。\n\n旧版本不保证兼容新版本的角色及旅程进度，请先备份存档；建议新开旅程，联机全队使用相同版本。\n\n是否继续？", $"將模組切換到 {Label(target)}，保留當前啟動器和個人存檔。\n\n舊版本不保證相容新版本的角色及旅程進度，請先備份存檔；建議新開旅程，聯機全隊使用相同版本。\n\n是否繼續？", $"Switch to {Label(target)} and keep the launcher and saves? Back up saves first. Older versions may not support newer characters or journeys. Start a fresh run and match versions in co-op."),
                        LauncherLanguage.Pick("切换模组版本", "切換模組版本", "Switch mod version"), MessageBoxButtons.OKCancel, MessageBoxIcon.Warning, MessageBoxDefaultButton.Button2) != DialogResult.OK) {
                        Progress(kind, "cancelled"); return;
                    }
                }
                var launcherVersion = typeof(TowerHost).Assembly.GetName().Version?.ToString(3) ?? "";
                var keepLauncher = installedState != null && (targetTag != null ||
                    Version.TryParse(launcherVersion, out var localLauncher) && Version.TryParse(target.LauncherVersion, out var remoteLauncher) && localLauncher > remoteLauncher);
                var plan = await Task.Run(() =>
                {
                    var cache = HashCache.Load(paths.InstallDir);
                    if (verify) cache.Clear();
                    return keepLauncher ? VersionSwitch.Plan(paths.InstallDir, target, cache, launcherVersion) : Planner.Plan(paths.InstallDir, target, cache);
                }, cancel.Token);
                cancel.Token.ThrowIfCancellationRequested();
                if (plan.UpToDate)
                {
                    sessionTotal = -1;
                    Progress(kind, "finished");
                    SetStatus($"当前版本已完整（{Label(target)} · {lines.Chosen}）");
                    PushStatus();
                    var generatedAssets = UsesLocalAssets();
                    Toast(verify ? (generatedAssets ? "下载文件校验完成；本地生成资源将在启动前检查并修复" : "校验完成：文件都完整") : "已是最新版本", "success");
                    return;
                }
                if (sessionTotal < plan.DownloadBytes) sessionTotal = plan.DownloadBytes;
                var reporter = new Reporter(this, kind, sessionTotal - plan.DownloadBytes, sessionTotal, cancel.Token);
                Log.Write($"{(verify ? "校验" : "更新")}到 {Label(target)}（{lines.Chosen}）：写入 {plan.Writes.Count} 个文件，删除 {plan.Deletes.Count} 个，下载 {Size(plan.DownloadBytes)}");
                await Task.Run(() => new Updater(paths.InstallDir, lines).ApplyAsync(plan, reporter, cancel.Token), cancel.Token);
                Expansion.SyncCoreRuntime(paths.InstallDir, Log.Write);
                await CleanExpansionsAsync(false);
                sessionTotal = -1;
                Progress(kind, "finished", 100);
                SetStatus($"当前版本：{Label(target)}（{lines.Chosen}）");
                PushStatus();
                Finished(plan, kind, verify);
            }
            catch (OperationCanceledException) when (cancel.IsCancellationRequested)
            {
                if (pausing) Progress(kind, "paused", paused: true);
            }
            catch (Exception e)
            {
                Log.Write("更新失败：" + e);
                Progress(kind, "failed", error: Describe(e));
            }
            finally
            {
                installing = false;
                running = null;
                cancel.Dispose();
            }
        }

        void Finished(UpdatePlan plan, string kind, bool verify)
        {
            var version = Label(plan.Target);
            var text = verify ? $"校验完成：修复了 {plan.Writes.Count} 个文件（下载 {Size(plan.DownloadBytes)}）"
                : kind == "install" ? $"安装完成：{version}"
                : plan.InstalledVersion > plan.Target.Version ? $"已回退到 {version}，保留当前启动器（下载 {Size(plan.DownloadBytes)}）"
                : $"已更新到 {version}，只下载了 {Size(plan.DownloadBytes)}";
            var restart = plan.Writes.Any(w => LauncherPaths.IsLauncherBinary(w.Path));
            if (UsesLocalAssets()) text += "。本地资源将在启动前生成或修复";
            if (restart) text += "。启动器本身也更新了，重启后生效";
            int? ms = restart ? 0 : 6000;
            if (plan.Writes.Any(w => LauncherPaths.IsLauncherUi(w.Path)))
            {
                // 界面文件换了：重新加载页面，提示等页面就绪后再显示
                pendingToast = (text, ms, restart);
                _ = ReloadSoonAsync();
                return;
            }
            Done(text, ms, restart);
        }

        /// <summary>
        /// 重开启动器：先拉起新进程（带上本进程 ID，它会等这边退出后再接手“只开一个”的锁），再关掉自己。
        /// 正在下载或安装时不重启，免得打断。
        /// </summary>
        void Restart()
        {
            if (running != null) { Toast("正在更新，完成后再重启", "warn"); return; }
            Log.Write("重启启动器");
            Process.Start(new ProcessStartInfo(Application.ExecutablePath, $"--wait-for {Process.GetCurrentProcess().Id}") { UseShellExecute = false, WorkingDirectory = paths.InstallDir })?.Dispose();
            form.Close();
        }

        async Task ReloadSoonAsync()
        {
            await Task.Delay(1200);
            form.ReloadPage();
        }

        void Stop(bool pause)
        {
            if (!pause) sessionTotal = -1;
            if (running == null) return;
            pausing = pause;
            running.Cancel();
        }

        /// <summary>下载线程报来的进度：换算成这一轮的总进度和平滑后的速度再推给页面</summary>
        sealed class Reporter : IProgress<UpdateProgress>
        {
            readonly TowerHost host;
            readonly string kind;
            readonly long already, total;
            readonly CancellationToken cancel;
            readonly Stopwatch clock = Stopwatch.StartNew();
            readonly object gate = new object();
            long lastBytes;
            double lastTime, speed;

            public Reporter(TowerHost host, string kind, long already, long total, CancellationToken cancel)
            {
                this.host = host; this.kind = kind; this.already = already; this.total = total; this.cancel = cancel;
            }

            public void Report(UpdateProgress value)
            {
                if (cancel.IsCancellationRequested) return;
                if (value.Phase == UpdatePhase.Installing)
                {
                    host.installing = true;
                    host.Progress(kind, "installing", 100);
                    return;
                }
                if (value.Phase != UpdatePhase.Downloading) return;
                double rate;
                lock (gate)
                {
                    var now = clock.Elapsed.TotalSeconds;
                    if (value.DoneBytes > lastBytes && now - lastTime >= 0.3)
                    {
                        var instant = (value.DoneBytes - lastBytes) / (now - lastTime);
                        speed = speed == 0 ? instant : speed * 0.6 + instant * 0.4;
                        lastBytes = value.DoneBytes;
                        lastTime = now;
                    }
                    rate = speed;
                }
                var done = already + value.DoneBytes;
                host.Progress(kind, "downloading", total == 0 ? 100 : done * 100.0 / total, total, rate);
            }
        }

        static bool GameRunning()
        {
            var processes = Process.GetProcessesByName("eldenring");
            var alive = false;
            foreach (var process in processes) {
                using (process) {
                    try { alive |= !process.HasExited; }
                    catch (InvalidOperationException) { }
                    catch (Win32Exception) { alive = true; }
                }
            }
            return alive;
        }

        // ---------------- 联机大厅 ----------------
        // 房主：在这里开房（房间名、人数、可选房间密码），启动器生成无缝联机密码写进配置，再把房间信息写进模组目录的
        // tower-lobby.json，游戏里的 DLL 用 Steam 大厅公开房间（native/src/lobby.rs）。其他人：列出房间，点加入时
        // 启动器写入这个房间的无缝联机密码再启动游戏。玩家全程不用看、也不用填无缝联机密码。

        LobbyClient? steam;
        List<LobbyRoom> rooms = new List<LobbyRoom>();
        bool lobbyListing;
        bool lobbyConnecting;
        string? queuedLobbyQuery;
        int lobbyGeneration;
        string LobbyDir => string.IsNullOrEmpty(settings.ExpansionId) ? paths.InstallDir : Expansion.Folder(paths.InstallDir,settings.ExpansionId);
        string LobbyFile => Path.Combine(LobbyDir, "tower-lobby.json");
        string BaseLobbyVersion()
        {
            var state = InstallState.Load(paths.InstallDir);
            if (state == null) return "dev";
            return state.DisplayVersion.Length > 0 ? state.DisplayVersion : "v" + state.Version;
        }
        string LobbyVersion()
        {
            if (!string.IsNullOrEmpty(settings.ExpansionId)) {
                try { return Expansion.NetworkVersion(paths.InstallDir,settings.ExpansionId); }
                catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) {
                    throw new InvalidOperationException("无法读取联机文件，请校验并修复文件。"+e.Message,e);
                }
            }
            return BaseLobbyVersion();
        }
        (string[] ReadyPacks, Func<string, string?> VersionForPack) BuildLobbyPackCache()
        {
            var readyPacks = Expansion.DiscoverReady(paths.InstallDir).Where(Expansion.IsMainProfile).ToArray();
            var readySet = new HashSet<string>(readyPacks, StringComparer.Ordinal);
            var cache = new Dictionary<string, string?>(StringComparer.Ordinal);
            string? VersionForPack(string packId)
            {
                packId = packId ?? "";
                if (cache.TryGetValue(packId, out var cached)) return cached;
                string? result = null;
                if (packId.Length == 0) result = BaseLobbyVersion();
                else if (readySet.Contains(packId)) {
                    try { result = Expansion.NetworkVersion(paths.InstallDir, packId); }
                    catch (Exception e) when (e is IOException || e is UnauthorizedAccessException) { result = null; }
                }
                cache[packId] = result;
                return result;
            }
            return (readyPacks, VersionForPack);
        }
        RoomExpansionSync EvaluateRoomSync(LobbyRoom room, string activeVersion, string[] readyPacks, Func<string, string?> versionForPack)
        {
            var readySet = new HashSet<string>(readyPacks, StringComparer.Ordinal);
            return LobbyLaunch.EvaluateExpansionSync(
                room,
                settings.ExpansionId ?? "",
                activeVersion,
                id => readySet.Contains(id),
                id => Expansion.IsMainProfile(id) && Expansion.CanCombine(paths.InstallDir, id),
                versionForPack,
                readyPacks);
        }
        void CloseLobby()
        {
            lobbyGeneration++; queuedLobbyQuery = null;
            if (steam == null) return;
            try { steam.Dispose(); } catch (Exception e) { Log.Write("关闭 Steam 大厅连接：" + e.Message); }
            steam = null;
        }
        async Task LobbyListAsync(string query = "")
        {
            if (lobbyConnecting) { queuedLobbyQuery = query; return; }
            if (lobbyListing) { queuedLobbyQuery = query; return; }
            query = (query ?? "").Trim();
            if (query.Length > 80 || query.Any(char.IsControl)) { form.Post("lobby", "rooms", new { error = "房间名无效" }); return; }
            var gameDir = GameDir() ?? FindGameDir();
            if (gameDir == null) { form.Post("lobby", "rooms", new { error = "没有找到游戏目录，请先在设置里选择" }); return; }
            if (!await EnsureMainAsync()) { form.Post("lobby", "rooms", new { error = "请先完成主包安装" }); return; }
            lobbyListing = true;
            var generation = lobbyGeneration;
            try
            {
                if (steam == null) ValidateNetwork(gameDir);
                steam ??= new LobbyClient(gameDir, settings.Network);
                rooms = await steam.ListAsync(query);
                if (generation != lobbyGeneration) return;
                var (version, readyPacks, versionForPack) = await Task.Run(() =>
                {
                    var v = LobbyVersion();
                    var (rp, vfp) = BuildLobbyPackCache();
                    foreach (var p in rp) vfp(p);
                    return (v, rp, vfp);
                });
                if (generation != lobbyGeneration) return;
                form.Post("lobby", "rooms", new
                {
                    version,
                    activePack = settings.ExpansionId ?? "",
                    limited = steam.ListLimited,
                    mine = OwnRoom(),
                    rooms = rooms.Select(r => RoomView(r, version, EvaluateRoomSync(r, version, readyPacks, versionForPack))).ToArray(),
                });
            }
            catch (Exception e) when (e is InvalidOperationException || e is TimeoutException || e is DllNotFoundException || e is EntryPointNotFoundException || e is BadImageFormatException)
            {
                if (generation != lobbyGeneration) return;
                Log.Write("大厅列表失败：" + e.Message);
                CloseLobby();
                form.Post("lobby", "rooms", new { error = e.Message });
            }
            finally {
                lobbyListing = false;
                if (queuedLobbyQuery != null) { var next = queuedLobbyQuery; queuedLobbyQuery = null; _ = LobbyListAsync(next); }
            }
        }
        object RoomView(LobbyRoom r, string version, RoomExpansionSync sync) => new {
            id = r.Id.ToString(), name = LobbyLaunch.SanitizeRoomName(r.Name, r.Code, r.Id), host = LobbyLaunch.SanitizeHostName(r.Code, r.Id), players = r.Players, max = r.Max, state = r.State, code = r.Code,
            locked = r.Locked, open = r.Open, started = r.Started, version = r.Version, sameVersion = r.Version == version,
            full = r.Max > 0 && r.Players >= r.Max, joinError = LobbyLaunch.JoinError(r, version),
            roomError = LobbyLaunch.RoomAvailabilityError(r),
            roomPack = sync.RoomPack, roomPackCode = sync.RoomPackCode,
            syncState = sync.State, syncMessage = sync.Message, canSyncJoin = sync.CanJoin,
            missingSingles = sync.MissingSingles, localPackVersion = sync.LocalVersion,
        };
        /// <summary>
        /// 自己开的房间（模组目录里的 tower-lobby.json 与 DLL 写的 tower-lobby-status.txt）：Steam 的大厅查询不一定列出自己开的房间，
        /// 这里单独显示房间名与状态（正在创建 / 已上线 / 创建失败及原因）；游戏没在运行时不显示
        /// </summary>
        object? OwnRoom()
        {
            if (!GameRunning() || !File.Exists(LobbyFile)) return null;
            string name, code;
            try { using var doc = JsonDocument.Parse(File.ReadAllText(LobbyFile)); name = Text(doc.RootElement, "name"); code = LobbyLaunch.NormalizeRoomCode(Text(doc.RootElement, "code")) ?? ""; }
            catch (Exception e) when (e is JsonException || e is IOException) { return null; }
            var statusFile = Path.Combine(LobbyDir, "tower-lobby-status.txt");
            var line = File.Exists(statusFile) && File.GetLastWriteTimeUtc(statusFile) >= File.GetLastWriteTimeUtc(LobbyFile) ? File.ReadAllText(statusFile).Trim() : "";
            var space = line.IndexOf(' ');
            var state = space > 0 ? line.Substring(0, space) : line;
            var detail = space > 0 ? line.Substring(space + 1) : "";
            return new
            {
                name = LobbyLaunch.SanitizeRoomName(name, code, 0), code,
                state = state.Length == 0 ? "missing" : state,
                detail = state == "open"
                    ? (detail == "1" ? "已在 Steam 上线，队友可以加入" : "已在 Steam 上线，但你还没用无缝联机的道具开启联机，队友暂时连不上")
                    : state.Length == 0 ? "游戏里还没有开始创建：确认游戏用的是新版模组，并已进入游戏" : detail,
                ready = state == "open" && detail == "1",
            };
        }
        /// <summary>写入这个房间的无缝联机密码，并切到无缝联机模式</summary>
        bool UseSeamlessPassword(string password)
        {
            if (!(Seamless() is { } seamless) || !seamless.Installed) { Toast("没有找到无缝联机：请先安装无缝联机（设置 → 联机）", "error", 0); return false; }
            seamless.Write(SeamlessSettings.Password, password);
            settings.Mode = HostSettings.Seamless;
            settings.Save(paths.SettingsFile);
            PushStatus();
            return true;
        }
        async Task LobbyHostAsync(JsonElement payload)
        {
            if (!await EnsureMainAsync() || !BeginLobbyAction()) return;
            var generation = lobbyGeneration;
            try {
            var tag = Text(payload, "tag").Trim();
            var place = Text(payload, "place").Trim();
            var num = Text(payload, "num").Trim();
            var name = !string.IsNullOrEmpty(tag) || !string.IsNullOrEmpty(place)
                ? (LobbyLaunch.BuildSafeRoomName(tag, place, num) ?? "")
                : Text(payload, "name").Trim();
            var roomPassword = Text(payload, "password");
            var confirmedExpansion = Flag(payload, "confirmedExpansion");
            var expectedExpansion = Text(payload, "expectedExpansion");
            var max = payload.ValueKind == JsonValueKind.Object && payload.TryGetProperty("max", out var m) && m.TryGetInt32(out var n) ? n : 4;
            if (!LobbyLaunch.IsSafeRoomName(name)) { Toast("请从预设标签和主题代号中选择房间名", "warn"); return; }
            if (max < 2 || max > 6) { Toast("房间人数为 2–6", "warn"); return; }
            if (roomPassword.Length > 32) { Toast("房间密码最多 32 个字", "warn"); return; }
            if (!confirmedExpansion) { Toast("请先勾选确认本次开房使用的拓展包后再启动", "warn", 6000); return; }
            var activePack = settings.ExpansionId ?? "";
            if (!string.Equals(expectedExpansion, activePack, StringComparison.Ordinal)) {
                Toast("当前拓展包已变更，请重新确认拓展包后再开房", "warn", 6000);
                PushExpansion();
                return;
            }
            if (!string.IsNullOrEmpty(activePack) && !Expansion.Ready(paths.InstallDir, activePack)) {
                Toast("当前拓展包缺失或不完整，请先重新下载或转换后再开房", "error", 6000);
                PushExpansion();
                return;
            }
            var locked = roomPassword.Length > 0;
            var salt = locked ? SteamLobby.RandomSalt() : "";
            var seamlessPassword = locked ? SteamLobby.Derive(salt, roomPassword) : SteamLobby.RandomPassword();
            await LaunchAsync(lobbyHost: true, prepare: () =>
            {
                if (!UseSeamlessPassword(seamlessPassword)) return false;
                var room = new Dictionary<string, object> { ["name"] = name, ["code"] = LobbyLaunch.NewRoomCode(), ["max"] = max, ["locked"] = locked, ["salt"] = salt, ["password"] = locked ? "" : seamlessPassword, ["version"] = LobbyVersion(), ["password_sha256"] = LobbyLaunch.Fingerprint(seamlessPassword) };
                File.WriteAllText(LobbyFile, JsonSerializer.Serialize(room), new UTF8Encoding(false));
                var statusFile = Path.Combine(LobbyDir, "tower-lobby-status.txt");
                if (File.Exists(statusFile)) File.Delete(statusFile);
                Log.Write($"大厅开房：{name}，{max} 人，{(locked ? "私密" : "公开")}，拓展包={(string.IsNullOrEmpty(activePack) ? "base" : activePack)}");
                form.Post("lobby", "launching", new { });
                return true;
            });
            } finally { EndLobbyAction(generation); }
        }
        bool BeginLobbyAction()
        {
            if (lobbyConnecting) { Toast("正在加入房间，请稍候", "info"); return false; }
            if (lobbyListing) { Toast("正在查询房间，请稍候", "info"); form.Post("lobby", "idle", new { }); return false; }
            if (!CanPrepareLaunch()) { form.Post("lobby", "idle", new { }); return false; }
            lobbyConnecting = true;
            form.Post("lobby", "busy", new { });
            return true;
        }
        void EndLobbyAction(int generation)
        {
            lobbyConnecting = false;
            if (generation == lobbyGeneration) form.Post("lobby", "idle", new { });
            if (queuedLobbyQuery != null) { var next = queuedLobbyQuery; queuedLobbyQuery = null; _ = LobbyListAsync(next); }
        }
        Task LobbyJoinAsync(JsonElement payload) => LobbyConnectAsync(
            Text(payload, "id"), "", Text(payload, "password"), false,
            Flag(payload, "confirmSync"), Text(payload, "targetPack"));
        async Task LobbyConnectAsync(string? id, string code, string roomPassword, bool quick, bool confirmSync = false, string targetPack = "")
        {
            if (!await EnsureMainAsync() || !BeginLobbyAction()) return;
            var generation = lobbyGeneration;
            try {
            var gameDir = GameDir() ?? FindGameDir();
            if (gameDir == null) throw new InvalidOperationException("请先在设置里选择游戏目录");
            if (steam == null) ValidateNetwork(gameDir);
            steam ??= new LobbyClient(gameDir, settings.Network);
            var currentVersion = await Task.Run(LobbyVersion);
            LobbyRoom? room;
            if (quick) {
                var candidate = LobbyLaunch.QuickCandidate(await steam.QuickRoomsAsync(currentVersion), currentVersion);
                if (generation != lobbyGeneration) return;
                room = candidate == null ? null : await steam.RefreshAsync(candidate);
            } else if (id == null) room = await steam.FindCodeAsync(code);
            else {
                var previous = rooms.FirstOrDefault(r => r.Id.ToString() == id);
                room = previous == null ? null : await steam.RefreshAsync(previous);
            }
            if (generation != lobbyGeneration) return;
            if (room == null) throw new InvalidOperationException(quick
                ? "当前拓展包暂无可快速加入的公开队伍，可在房间列表查看其他拓展包房间并同步，或自己开房等待队友"
                : "未找到房间，可能已关闭；请确认房间码或刷新列表");
            var availError = LobbyLaunch.RoomAvailabilityError(room);
            if (availError != null) throw new InvalidOperationException(availError);
            if (quick && room.Locked) throw new InvalidOperationException("房间已改为私密，请重新快速加入");

            var (readyPacks, versionForPack) = await Task.Run(() =>
            {
                var (rp, vfp) = BuildLobbyPackCache();
                foreach (var p in rp) vfp(p);
                return (rp, vfp);
            });
            var sync = EvaluateRoomSync(room, currentVersion, readyPacks, versionForPack);
            rooms.RemoveAll(r => r.Id == room.Id);
            rooms.Add(room);

            // 必须先经过拓展包同步确认弹窗（包含快速加入、房间码、点击加入），未确认前一律不启动游戏
            if (!confirmSync) {
                form.Post("lobby", "confirm", new {
                    room = RoomView(room, currentVersion, sync),
                    activePack = settings.ExpansionId ?? "",
                    version = currentVersion,
                });
                return;
            }

            if (!Expansion.IsMainProfile(sync.RoomPack))
                throw new InvalidOperationException("该房间使用旧版资源，请房主更新至合并主包。");
            if (!sync.CanJoin) throw new InvalidOperationException(sync.Message);
            var activePack = settings.ExpansionId ?? "";
            if (sync.State == "switchable") {
                if (!string.Equals(targetPack, sync.RoomPack, StringComparison.Ordinal))
                    throw new InvalidOperationException("房间拓展包已变化，请重新确认同步后再加入");
                if (!string.IsNullOrEmpty(sync.RoomPack) && !Expansion.Ready(paths.InstallDir, sync.RoomPack))
                    throw new InvalidOperationException("目标拓展包已不完整，请前往拓展包设置重新安装或转换");
                settings.ExpansionId = sync.RoomPack;
                settings.ExpansionRoot = paths.InstallDir;
                settings.Save(paths.SettingsFile);
                PushExpansion();
                PushStatus();
                Log.Write($"联机大厅同步拓展包：{(string.IsNullOrEmpty(sync.RoomPack) ? "base" : sync.RoomPack)}");
            } else if (!string.Equals(targetPack, activePack, StringComparison.Ordinal)) {
                throw new InvalidOperationException("当前拓展包已变更，请重新确认同步后再加入");
            }

            var finalVersion = LobbyVersion();
            var reason = LobbyLaunch.JoinError(room, finalVersion);
            if (reason != null) throw new InvalidOperationException(reason);

            if (room.Locked && roomPassword.Length == 0) {
                Toast("请输入房间密码", "warn");
                return;
            }
            string password;
            if (room.Locked)
            {
                if (room.Salt.Length < 16) { Toast("房间数据不完整，请刷新列表", "warn"); return; }
                password = SteamLobby.Derive(room.Salt, roomPassword);
            }
            else password = room.Password;
            if (password.Length < 8) { Toast("房间数据不完整，请刷新列表", "warn"); return; }
            var passwordError = LobbyLaunch.PasswordError(room.Locked, password, room.PasswordFingerprint);
            if (passwordError != null) { Toast(passwordError, "warn", 6000); return; }
            await LaunchAsync(prepare: () =>
            {
                if (generation != lobbyGeneration) return false;
                if (!UseSeamlessPassword(password)) return false;
                Log.Write($"大厅加入：{LobbyLaunch.SanitizeRoomName(room.Name, room.Code, room.Id)}（房主 {LobbyLaunch.SanitizeHostName(room.Code, room.Id)}），已确认同步拓展包={(string.IsNullOrEmpty(settings.ExpansionId) ? "base" : settings.ExpansionId)}");
                form.Post("lobby", "launching", new { });
                return true;
            });
            } catch (Exception e) when (e is InvalidOperationException || e is TimeoutException || e is IOException || e is UnauthorizedAccessException || e is DllNotFoundException || e is EntryPointNotFoundException || e is BadImageFormatException) {
                if (generation == lobbyGeneration) { Log.Write("加入队伍失败：" + e.Message); Toast(e.Message, "warn", 6000); }
            } finally { EndLobbyAction(generation); }
        }

        // ---------------- 启动游戏 ----------------

        /// <summary>
        /// 和 Start-Solo.cmd / Start-Seamless.cmd 走同一个 Start-Tower.ps1，只是不开控制台窗口；
        /// 脚本失败时把原因写进 -ErrorFile，这里读出来提示。
        /// </summary>
        bool CanPrepareLaunch()
        {
            if (combining != "") { Toast("请等待拓展包生成完成", "warn"); return false; }
            var workerRunning = false;
            if (launchWorker.HasValue) {
                try {
                    using var worker = Process.GetProcessById(launchWorker.Value.Id);
                    workerRunning = !worker.HasExited && worker.StartTime.ToUniversalTime() == launchWorker.Value.Started;
                } catch (ArgumentException) { }
                catch (InvalidOperationException) { }
                catch (Win32Exception) { workerRunning = true; }
                if (!workerRunning) launchWorker = null;
            }
            if(LocalAssetPreparationBusy()) {
                Toast("已有本地资源生成任务正在运行，请等待完成后再启动", "info", 6000);
                return false;
            }
            var reason = LobbyLaunch.BlockReason(GameRunning(), launching, workerRunning, running != null);
            if (reason == null) return true;
            Toast(reason, "warn", 6000);
            return false;
        }

        void PushLaunchProgress()
        {
            var p = launchProgress;
            if (p == null) return;
            form.Post("game", "launchProgress", new { game = Game, phase = p.Phase, text = p.Text, detail = p.Detail,
                done = p.Done, total = p.Total, percent = p.Percent, elapsed = p.Seconds, active = !p.Terminal });
        }

        string combining = "";
        string packStep = "";
        string packDetail = "";
        int packProgress = -1;
        long packStartedAt = 0;
        bool packCanCancel;
        CancellationTokenSource? packDownloadCts;

        static int StepProgress(string step) => step switch
        {
            "download" => 10,
            "extract" => 75,
            "restore_base" => 88,
            "copy" => 12,
            "params" => 28,
            "icons" => 40,
            "motions" => 45,
            "routing" => 82,
            "pools" => 88,
            "compile" => 92,
            "verify" => 96,
            _ => 10
        };

        void ApplyPackLogLine(string line)
        {
            if (line.StartsWith("PACK_STEP ", StringComparison.Ordinal))
            {
                packStep = line.Substring(10).Trim();
                packDetail = "";
                packProgress = Math.Max(packProgress, StepProgress(packStep));
                PushExpansion();
                return;
            }
            if (line.StartsWith("PACK_PROGRESS ", StringComparison.Ordinal))
            {
                var rest = line.Substring(14).Trim();
                var space = rest.IndexOf(' ');
                var ratio = space > 0 ? rest.Substring(0, space) : rest;
                var slash = ratio.IndexOf('/');
                if (slash > 0
                    && int.TryParse(ratio.Substring(0, slash), out var done)
                    && int.TryParse(ratio.Substring(slash + 1), out var total)
                    && total > 0)
                {
                    if (string.Equals(packStep, "motions", StringComparison.OrdinalIgnoreCase))
                    {
                        packProgress = Math.Max(packProgress, 45 + (int)Math.Round(35.0 * Math.Min(done, total) / total));
                        packDetail = LauncherLanguage.Pick(
                            $"合并动作与特效 ({done}/{total})",
                            $"合併動作與特效 ({done}/{total})",
                            $"Merging animations & effects ({done}/{total})");
                        PushExpansion();
                    }
                    else if (string.Equals(packStep, "icons", StringComparison.OrdinalIgnoreCase))
                    {
                        packProgress = Math.Max(packProgress, 40 + (int)Math.Round(42.0 * Math.Min(done, total) / total));
                        packDetail = LauncherLanguage.Pick(
                            $"还原图集与差分 ({done}/{total})",
                            $"還原圖集與差分 ({done}/{total})",
                            $"Restoring atlases & diffs ({done}/{total})");
                        PushExpansion();
                    }
                }
            }
        }

        void PushExpansion()
        {
            var singles = new[] { "shs" };
            var ready = Expansion.DiscoverReady(paths.InstallDir);
            var canCombineTools = Expansion.CanCombineTools(paths.InstallDir);
            var canConvertTools = Expansion.CanConvertTools(paths.InstallDir);
            var downloadable = Array.Empty<string>();
            form.Post("expansion", "state", new {
                active = settings.ExpansionId,
                combining,
                packStep,
                packDetail,
                packProgress,
                packStartedAt,
                packCanCancel,
                singles,
                labels = Expansion.DiscoverLabels(paths.InstallDir, singles),
                canCombineTools,
                canConvertTools,
                convertible = singles,
                downloadable,
                buildable = Expansion.Ids.Where(id => Expansion.CanCombine(paths.InstallDir, id)).ToArray(),
                ready
            });
        }

        void CancelExpansionDownload()
        {
            var cts = packDownloadCts;
            if (cts == null) return;
            try { cts.Cancel(); } catch (ObjectDisposedException) { }
            packCanCancel = false;
            packDetail = "正在取消下载…";
            PushExpansion();
        }

        static async Task<string> ComputeFileSha256Async(string filePath, CancellationToken ct)
        {
            return await Task.Run(() =>
            {
                using var sha = SHA256.Create();
                using var fs = File.OpenRead(filePath);
                var buf = new byte[1024 * 1024];
                int n;
                while ((n = fs.Read(buf, 0, buf.Length)) > 0)
                {
                    ct.ThrowIfCancellationRequested();
                    sha.TransformBlock(buf, 0, n, null, 0);
                }
                sha.TransformFinalBlock(Array.Empty<byte>(), 0, 0);
                return BitConverter.ToString(sha.Hash!).Replace("-", "").ToLowerInvariant();
            }, ct);
        }

        static HttpClient CreateDirectCdnClient(bool useProxy)
        {
            var client = new HttpClient(new HttpClientHandler { UseProxy = useProxy, AllowAutoRedirect = true })
            {
                Timeout = TimeSpan.FromMinutes(15)
            };
            client.DefaultRequestHeaders.UserAgent.ParseAdd($"ErdtreeTowerLauncher/{typeof(TowerHost).Assembly.GetName().Version}");
            return client;
        }

        bool CheckInstallFiles(string id, string logs, bool import = false)
        {
            var missing = Expansion.MissingInstallFiles(paths.InstallDir, id, import);
            if (missing.Length == 0) return true;
            var names = string.Join(", ", missing);
            var message = LauncherLanguage.Pick(
                $"extensions 目录的以下文件缺失或为空，请先校验修复启动器文件。\n{names}",
                $"extensions 目錄的以下檔案遺失或為空，請先校驗修復啟動器檔案。\n{names}",
                $"Verify and repair the launcher. Missing or empty files under extensions\n{names}");
            ModLogs.RecordFailure(logs, "preflight", message);
            Toast(message, "error", 9000);
            return false;
        }

        async Task DownloadExpansionAsync(string id)
        {
            if (combining != "" || launching || lobbyConnecting || running != null) { Toast("请等待当前任务或游戏结束", "warn"); return; }
            id = (id ?? "").Trim().ToLowerInvariant();
            var logs = Path.Combine(paths.LaunchLogs, $"download-{id}-" + DateTime.Now.ToString("yyyyMMdd-HHmmss"));
            string label, baseUrl, partsManifest, dlTag, diffMarker, scriptName;
            if (id == "erte")
            {
                label = "黑暗之魂3 (ERTE)";
                baseUrl = "https://gitcode.com/tamikip/erdtree-tower/releases/download/erte-v146/";
                partsManifest = "ErdtreeTower-ERTE-Slim-v146.parts.sha256";
                dlTag = "erte-v146";
                diffMarker = "erte-diff";
                scriptName = "Install-ErteSlim.ps1";
            }
            else if (id == "convergence")
            {
                label = "法魂 (Convergence)";
                baseUrl = "https://gitcode.com/tamikip/erdtree-tower/releases/download/convergence-v149/";
                partsManifest = "ErdtreeTower-Convergence-Slim-v149.parts.sha256";
                dlTag = "convergence-v149";
                diffMarker = "conv-diff";
                scriptName = "Install-ConvSlim.ps1";
            }
            else
            {
                Toast("该拓展包暂不支持启动器内一键下载", "warn");
                return;
            }
            if (!CheckInstallFiles(id, logs) || !CanPrepareLaunch()) return;
            var gameDir = GameDir() ?? FindGameDir() ?? ChooseGameDir(false);
            if (gameDir == null) return;

            var targetDir = Expansion.Folder(paths.InstallDir, id);
            bool overwrite = false;
            if (Directory.Exists(targetDir))
            {
                var confirm = MessageBox.Show(form,
                    LauncherLanguage.Pick(
                        $"「{label}」已存在。重新下载安装将先自动备份旧目录，再重新还原。\n确定继续吗？",
                        $"「{label}」已存在。重新下載安裝將先自動備份舊目錄，再重新還原。\n確定繼續嗎？",
                        $"{label} is already installed. Re-downloading will back up the old folder first. Continue?"),
                    label, MessageBoxButtons.OKCancel, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2);
                if (confirm != DialogResult.OK) return;
                overwrite = true;
            }

            var dlRoot = Path.Combine(paths.InstallDir, "expansions", ".downloads", dlTag);
            var extractDir = Path.Combine(dlRoot, "extracted");

            combining = id;
            packStep = "download";
            packDetail = "正在连接国内下载线路并获取分卷清单…";
            packProgress = 5;
            packStartedAt = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            packCanCancel = true;
            var cts = new CancellationTokenSource();
            packDownloadCts = cts;
            PushExpansion();

            bool useProxy = false;
            try
            {
                Directory.CreateDirectory(dlRoot);
                var ct = cts.Token;

                // 1. 获取分卷校验清单（优先直连国内 GitCode CDN，避免代理慢/超时；直连不通自动回退系统代理）
                string manifestText;
                try
                {
                    using var direct = CreateDirectCdnClient(false);
                    using var resp = await direct.GetAsync(baseUrl + partsManifest, ct);
                    resp.EnsureSuccessStatusCode();
                    manifestText = await resp.Content.ReadAsStringAsync();
                }
                catch (HttpRequestException)
                {
                    useProxy = true;
                    using var proxied = CreateDirectCdnClient(true);
                    using var resp = await proxied.GetAsync(baseUrl + partsManifest, ct);
                    resp.EnsureSuccessStatusCode();
                    manifestText = await resp.Content.ReadAsStringAsync();
                }

                var dlPrefix = Path.GetFullPath(dlRoot).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) + Path.DirectorySeparatorChar;
                var parts = new List<(string Sha256, string Name)>();
                foreach (var rawLine in manifestText.Split(new[] { '\r', '\n' }, StringSplitOptions.RemoveEmptyEntries))
                {
                    var m = Regex.Match(rawLine.Trim(), @"^([0-9a-fA-F]{64})\s+\*?(.+)$");
                    if (!m.Success) continue;
                    var name = m.Groups[2].Value.Trim();
                    if (string.IsNullOrEmpty(name) || name == "." || name == ".."
                        || Path.GetFileName(name) != name
                        || name.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0
                        || !Path.GetFullPath(Path.Combine(dlRoot, name)).StartsWith(dlPrefix, StringComparison.OrdinalIgnoreCase))
                    {
                        throw new InvalidOperationException("分卷校验清单包含非法文件名：" + name);
                    }
                    parts.Add((m.Groups[1].Value.ToLowerInvariant(), name));
                }
                if (parts.Count == 0)
                    throw new InvalidOperationException("分卷校验清单为空或格式异常");

                // 2. 并发下载分卷并校验 SHA-256（最多 3 卷并发，已存在且校验通过的分卷自动跳过，支持断点续传）
                ServicePointManager.DefaultConnectionLimit = Math.Max(ServicePointManager.DefaultConnectionLimit, 8);
                using var cdn = CreateDirectCdnClient(useProxy);
                const int maxConcurrency = 3;
                using var sem = new SemaphoreSlim(maxConcurrency);
                using var linkedCts = CancellationTokenSource.CreateLinkedTokenSource(ct);
                var partReceived = new long[parts.Count];
                var partTotal = new long[parts.Count];
                var partDone = new bool[parts.Count];
                int completedParts = 0;
                long sessionBytes = 0;
                long lastTickMs = 0;
                long lastSessionBytes = 0;
                double smoothBps = 0;
                var speedSw = Stopwatch.StartNew();
                var progressLock = new object();

                void ReportDownloadProgress(bool force = false)
                {
                    bool shouldPush = false;
                    lock (progressLock)
                    {
                        var nowMs = speedSw.ElapsedMilliseconds;
                        if (force || nowMs - lastTickMs >= 400)
                        {
                            var dtMs = nowMs - lastTickMs;
                            if (dtMs >= 200)
                            {
                                var instBps = (sessionBytes - lastSessionBytes) / Math.Max(0.05, dtMs / 1000.0);
                                smoothBps = smoothBps <= 0 ? instBps : smoothBps * 0.65 + instBps * 0.35;
                                lastTickMs = nowMs;
                                lastSessionBytes = sessionBytes;
                            }
                            long sumRecv = 0;
                            double sumFrac = 0;
                            for (int k = 0; k < parts.Count; k++)
                            {
                                sumRecv += partReceived[k];
                                if (partDone[k]) sumFrac += 1.0;
                                else if (partTotal[k] > 0) sumFrac += Math.Max(0.0, Math.Min(1.0, (double)partReceived[k] / partTotal[k]));
                            }
                            var speedText = smoothBps >= 1048576
                                ? $"{smoothBps / 1048576.0:0.1} MB/s"
                                : $"{smoothBps / 1024.0:0} KB/s";
                            packDetail = smoothBps > 0 && completedParts < parts.Count
                                ? $"并发下载中（已完成 {completedParts}/{parts.Count} 卷）· {Size(sumRecv)} · {speedText}"
                                : $"并发下载中（已完成 {completedParts}/{parts.Count} 卷）· {Size(sumRecv)}";
                            if (parts.Count > 0)
                                packProgress = Math.Max(packProgress, 5 + (int)Math.Round(65.0 * sumFrac / parts.Count));
                            shouldPush = true;
                        }
                    }
                    if (shouldPush && !form.IsDisposed && form.IsHandleCreated)
                        form.BeginInvoke((Action)(() => { if (!form.IsDisposed) PushExpansion(); }));
                }

                var downloadTasks = new List<Task>(parts.Count);
                for (int partIdx = 0; partIdx < parts.Count; partIdx++)
                {
                    int idx = partIdx;
                    var (expectedSha, fileName) = parts[idx];
                    downloadTasks.Add(Task.Run(async () =>
                    {
                        var lct = linkedCts.Token;
                        await sem.WaitAsync(lct).ConfigureAwait(false);
                        try
                        {
                            lct.ThrowIfCancellationRequested();
                            var destPath = Path.Combine(dlRoot, fileName);
                            var partPath = destPath + ".part";
                            if (File.Exists(destPath))
                            {
                                var existingSha = await ComputeFileSha256Async(destPath, lct).ConfigureAwait(false);
                                if (string.Equals(existingSha, expectedSha, StringComparison.OrdinalIgnoreCase))
                                {
                                    long len = 0;
                                    try { len = new FileInfo(destPath).Length; } catch { }
                                    lock (progressLock)
                                    {
                                        partTotal[idx] = len;
                                        partReceived[idx] = len;
                                        partDone[idx] = true;
                                        completedParts++;
                                    }
                                    ReportDownloadProgress(true);
                                    return;
                                }
                                try { File.Delete(destPath); } catch { }
                            }

                            Exception? lastErr = null;
                            bool ok = false;
                            for (int attempt = 1; attempt <= 3 && !ok; attempt++)
                            {
                                lct.ThrowIfCancellationRequested();
                                try
                                {
                                    if (File.Exists(partPath)) File.Delete(partPath);
                                    lock (progressLock)
                                    {
                                        partReceived[idx] = 0;
                                        partTotal[idx] = 0;
                                    }
                                    using var req = new HttpRequestMessage(HttpMethod.Get, baseUrl + fileName);
                                    using var resp = await cdn.SendAsync(req, HttpCompletionOption.ResponseHeadersRead, lct).ConfigureAwait(false);
                                    resp.EnsureSuccessStatusCode();
                                    long totalBytes = resp.Content.Headers.ContentLength ?? -1;
                                    lock (progressLock)
                                    {
                                        partTotal[idx] = totalBytes > 0 ? totalBytes : 0;
                                    }
                                    using (var netStream = await resp.Content.ReadAsStreamAsync().ConfigureAwait(false))
                                    using (var fs = new FileStream(partPath, FileMode.Create, FileAccess.Write, FileShare.None, 131072, useAsync: true))
                                    {
                                        var buf = new byte[131072];
                                        int n;
                                        while ((n = await netStream.ReadAsync(buf, 0, buf.Length, lct).ConfigureAwait(false)) > 0)
                                        {
                                            await fs.WriteAsync(buf, 0, n, lct).ConfigureAwait(false);
                                            lock (progressLock)
                                            {
                                                partReceived[idx] += n;
                                                sessionBytes += n;
                                            }
                                            ReportDownloadProgress(false);
                                        }
                                    }
                                    var gotSha = await ComputeFileSha256Async(partPath, lct).ConfigureAwait(false);
                                    if (!string.Equals(gotSha, expectedSha, StringComparison.OrdinalIgnoreCase))
                                        throw new InvalidOperationException($"分卷 {fileName} SHA-256 校验不匹配");
                                    if (File.Exists(destPath)) File.Delete(destPath);
                                    File.Move(partPath, destPath);
                                    lock (progressLock)
                                    {
                                        if (partTotal[idx] < partReceived[idx]) partTotal[idx] = partReceived[idx];
                                        partDone[idx] = true;
                                        completedParts++;
                                    }
                                    ReportDownloadProgress(true);
                                    ok = true;
                                }
                                catch (OperationCanceledException) { throw; }
                                catch (Exception ex)
                                {
                                    lastErr = ex;
                                    Log.Write($"下载 {fileName} 第 {attempt} 次失败：{ex.Message}");
                                    if (attempt < 3)
                                    {
                                        await Task.Delay(1500 * attempt, lct).ConfigureAwait(false);
                                    }
                                }
                            }
                            if (!ok)
                            {
                                var err = lastErr ?? new InvalidOperationException($"下载 {fileName} 失败");
                                try { linkedCts.Cancel(); } catch { }
                                throw err;
                            }
                        }
                        finally
                        {
                            sem.Release();
                        }
                    }, linkedCts.Token));
                }
                try
                {
                    await Task.WhenAll(downloadTasks);
                }
                catch (OperationCanceledException) when (!ct.IsCancellationRequested)
                {
                    var realErr = downloadTasks
                        .Where(t => t.IsFaulted && t.Exception != null)
                        .SelectMany(t => t.Exception!.InnerExceptions)
                        .FirstOrDefault(e => !(e is OperationCanceledException));
                    if (realErr != null) throw realErr;
                    throw;
                }

                // 3. 使用内置 7z.exe 解压分卷归档
                packCanCancel = false;
                packStep = "extract";
                packProgress = Math.Max(packProgress, StepProgress("extract"));
                packDetail = "正在解压精简包（约 20~60 秒）…";
                if (!form.IsDisposed) PushExpansion();

                if (Directory.Exists(extractDir)) Directory.Delete(extractDir, true);
                Directory.CreateDirectory(extractDir);
                var firstPart = Path.Combine(dlRoot, parts[0].Name);
                var sevenZip = Path.Combine(paths.InstallDir, "extensions", "runtime", "7z.exe");
                var extractLogs = Path.Combine(logs, "extract");
                var extProc = LoggedLaunch.Start(sevenZip, $"x -y -o{Quote(extractDir)} {Quote(firstPart)}", dlRoot, extractLogs);
                await extProc.Completion;
                if (form.IsDisposed) return;
                if (extProc.ExitCode != 0)
                    throw new InvalidOperationException($"解压失败（7z 退出码 {extProc.ExitCode}，日志：{extractLogs}）");

                // 定位解压后含 diffMarker 的目录（兼容根层或单层子目录）
                var sourceDir = extractDir;
                if (!Directory.Exists(Path.Combine(sourceDir, diffMarker)))
                {
                    var sub = Directory.GetDirectories(extractDir).FirstOrDefault(d => Directory.Exists(Path.Combine(d, diffMarker)));
                    if (sub != null) sourceDir = sub;
                }

                // 4. 运行内置还原脚本安装拓展包（自动兼容当前基础包 DLL 版本）
                packStep = "copy";
                packDetail = "";
                packProgress = Math.Max(packProgress, StepProgress("restore_base"));
                PushExpansion();
                var exe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "WindowsPowerShell", "v1.0", "powershell.exe");
                var script = Path.Combine(paths.InstallDir, "extensions", scriptName);
                var args = $"-NoProfile -NonInteractive -ExecutionPolicy Bypass -File {Quote(script)} -Tower {Quote(paths.InstallDir)} -Game {Quote(gameDir)} -SourceDir {Quote(sourceDir)}";
                if (overwrite) args += " -Overwrite";
                var installLogs = Path.Combine(logs, "install");
                var proc = LoggedLaunch.Start(exe, args, paths.InstallDir, installLogs);
                var reader = new LaunchLogReader(Path.Combine(installLogs, "stdout.log"));
                while (!proc.Completion.IsCompleted && !form.IsDisposed)
                {
                    await Task.WhenAny(proc.Completion, Task.Delay(800));
                    foreach (var line in reader.Read())
                    {
                        if (form.IsDisposed) break;
                        ApplyPackLogLine(line);
                    }
                }
                await proc.Completion;
                if (form.IsDisposed) return;
                if (proc.ExitCode != 0 || !Expansion.Ready(paths.InstallDir, id))
                {
                    var errDetail = "";
                    try
                    {
                        var errFile = Path.Combine(installLogs, "stderr.log");
                        if (File.Exists(errFile))
                        {
                            var first = File.ReadLines(errFile).FirstOrDefault(l => !string.IsNullOrWhiteSpace(l));
                            if (!string.IsNullOrWhiteSpace(first)) errDetail = "：" + first.Trim();
                        }
                    }
                    catch { }
                    throw new InvalidOperationException($"安装还原失败{errDetail}（日志：{installLogs}）");
                }

                // 5. 清理临时下载目录并对新装拓展包执行硬链接去重
                try { Directory.Delete(dlRoot, true); } catch { }
                try
                {
                    await Task.Run(() => ExpansionDedupe.DedupeSinglePack(paths.InstallDir, id, GameRunning, Log.Write));
                }
                catch (Exception ex) { Log.Write($"拓展包 {id} 安装后去重跳过：{ex.Message}"); }
                Toast($"{label} 主包资源已就绪。", "success", 7000);
            }
            catch (OperationCanceledException)
            {
                if (!form.IsDisposed) Toast("已取消下载（已校验完成的分卷已保留，下次点击可续传）", "warn", 6000);
            }
            catch (Exception ex)
            {
                ModLogs.RecordFailure(logs,packStep,ex.Message);
                Log.Write($"下载安装 {id} 失败：{ex}");
                if (!form.IsDisposed) Toast("下载安装失败：" + Describe(ex), "error", 9500);
            }
            finally
            {
                packDownloadCts = null;
                try { cts.Dispose(); } catch { }
                combining = "";
                packStep = "";
                packDetail = "";
                packProgress = -1;
                packStartedAt = 0;
                packCanCancel = false;
                if (!form.IsDisposed) PushExpansion();
            }
        }

        async Task ConvertExpansionAsync(string id)
        {
            if (combining != "" || launching || lobbyConnecting || running != null) { Toast("请等待当前任务或游戏结束", "warn"); return; }
            id = (id ?? "").Trim().ToLowerInvariant();
            if (!Expansion.ConvertibleSingles.Contains(id, StringComparer.Ordinal))
            {
                Toast("当前仅支持一键导入法魂或剑心修罗", "warn");
                return;
            }
            var logs = Path.Combine(paths.LaunchLogs, "convert-" + id + "-" + DateTime.Now.ToString("yyyyMMdd-HHmmss"));
            if (!CheckInstallFiles(id, logs, import: true) || !CanPrepareLaunch()) return;
            var gameDir = GameDir() ?? FindGameDir() ?? ChooseGameDir(false);
            if (gameDir == null) return;

            var label = id == "convergence" ? "法魂 (The Convergence v3.0.4.1，内置简中汉化)" : "剑心修罗 (SHS v0.4.6)";
            var folderHint = id == "convergence"
                ? "请选择「法魂」原 Mod 文件夹（包含 regulation.bin 的 mod 目录）"
                : "请选择「剑心修罗」原 Mod 文件夹（包含 regulation.bin 的 SHS 目录，旁需保留 dll 目录）";

            string? sourceDir = null;
            using (var dlg = new FolderBrowserDialog { Description = folderHint, ShowNewFolderButton = false })
            {
                if (dlg.ShowDialog(form) != DialogResult.OK || string.IsNullOrWhiteSpace(dlg.SelectedPath))
                    return;
                sourceDir = dlg.SelectedPath;
            }

            bool overwrite = false;
            var targetDir = Expansion.Folder(paths.InstallDir, id);
            if (Directory.Exists(targetDir))
            {
                var confirm = MessageBox.Show(form,
                    LauncherLanguage.Pick(
                        $"「{label}」已存在。继续重新导入将先自动备份旧目录，再重新转换。\n确定继续吗？",
                        $"「{label}」已存在。繼續重新匯入將先自動備份舊目錄，再重新轉換。\n確定繼續嗎？",
                        $"{label} is already installed. Re-importing will back up the old folder first. Continue?"),
                    label, MessageBoxButtons.OKCancel, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2);
                if (confirm != DialogResult.OK) return;
                overwrite = true;
            }

            combining = id;
            packStep = "copy";
            packDetail = "";
            packProgress = StepProgress("copy");
            packStartedAt = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            PushExpansion();
            try
            {
                var exe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "WindowsPowerShell", "v1.0", "powershell.exe");
                var script = Path.Combine(paths.InstallDir, "extensions", "Convert-User.ps1");
                var args = $"-NoProfile -NonInteractive -ExecutionPolicy Bypass -File {Quote(script)} -Pack {id} -Source {Quote(sourceDir)} -Game {Quote(gameDir)}";
                if (overwrite) args += " -Overwrite";
                var proc = LoggedLaunch.Start(exe, args, paths.InstallDir, logs);
                var reader = new LaunchLogReader(Path.Combine(logs, "stdout.log"));
                while (!proc.Completion.IsCompleted && !form.IsDisposed)
                {
                    await Task.WhenAny(proc.Completion, Task.Delay(800));
                    foreach (var line in reader.Read())
                    {
                        if (form.IsDisposed) break;
                        ApplyPackLogLine(line);
                    }
                }
                await proc.Completion;
                if (form.IsDisposed) return;
                if (proc.ExitCode != 0 || !Expansion.Ready(paths.InstallDir, id))
                {
                    var errDetail = "";
                    try
                    {
                        var errFile = Path.Combine(logs, "stderr.log");
                        if (File.Exists(errFile))
                        {
                            var first = File.ReadLines(errFile).FirstOrDefault(l => !string.IsNullOrWhiteSpace(l));
                            if (!string.IsNullOrWhiteSpace(first)) errDetail = "：" + first.Trim();
                        }
                    }
                    catch { }
                    throw new InvalidOperationException($"{errDetail}（日志：{logs}）");
                }
                Toast($"{label} 转换完成！现在可以勾选并应用启用。", "success", 7000);
            }
            catch (Exception ex)
            {
                ModLogs.RecordFailure(logs,packStep,ex.Message);
                if (!form.IsDisposed) Toast("导入转换失败" + ex.Message, "error", 9500);
            }
            finally
            {
                combining = "";
                packStep = "";
                packDetail = "";
                packProgress = -1;
                packStartedAt = 0;
                if (!form.IsDisposed) PushExpansion();
            }
        }

        async Task<bool> EnsureMainAsync()
        {
            var id = settings.ExpansionId;
            if (!Expansion.IsMainProfile(id)) return false;
            if (!Expansion.Ready(paths.InstallDir, id))
                await SelectExpansionAsync(id);
            return !form.IsDisposed && settings.ExpansionId == id && Expansion.Ready(paths.InstallDir, id);
        }

        async Task SelectExpansionAsync(string id)
        {
            if (combining != "" || launching || lobbyConnecting || running != null) { Toast("请等待启动或更新完成", "warn"); return; }
            if (id != "" && !Expansion.Ids.Contains(id)) { PushExpansion(); Toast("拓展包名称无效", "warn"); return; }
            id = Expansion.MainProfile(id);
            bool build = !Expansion.Ready(paths.InstallDir, id);
            var logs = Path.Combine(paths.LaunchLogs, "combine-" + DateTime.Now.ToString("yyyyMMdd-HHmmss"));
            if (build) {
                if (!CanPrepareLaunch()) return;
                if (id == Expansion.Shura && !Expansion.Ready(paths.InstallDir, "shs")) {
                    Toast("请先导入剑心修罗，或切换至仅主包。","warn"); return;
                }
                if ((Expansion.UseUserCombine(paths.InstallDir) || !Expansion.CanCombineTools(paths.InstallDir))
                    && !CheckInstallFiles(id, logs)) return;
                foreach (var part in Expansion.DownloadableSingles) {
                    if (Expansion.Ready(paths.InstallDir, part)) continue;
                    await DownloadExpansionAsync(part);
                    if (form.IsDisposed || !Expansion.Ready(paths.InstallDir, part)) return;
                }
            }
            if (build && !Expansion.CanCombine(paths.InstallDir,id)) { PushExpansion(); Toast("拓展包不完整，请先转换", "warn"); return; }
            if (build && !CanPrepareLaunch()) return;
            if (id == Expansion.Shura && id != settings.ExpansionId && MessageBox.Show(form,
                LauncherLanguage.Pick("此包会加载本地脚本和 DLL。仅启用自己转换的可信文件。继续吗？","此包會載入本機腳本和 DLL。僅啟用自己轉換的可信檔案。繼續嗎？","This pack loads local scripts and DLLs. Only use trusted local conversions. Continue?"),
                id,MessageBoxButtons.OKCancel,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.OK) return;
            if (build) {
                combining = id;
                packStep = "copy";
                packDetail = "";
                packProgress = StepProgress("copy");
                packStartedAt = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
                PushExpansion();
                try {
                    var exe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System),"WindowsPowerShell","v1.0","powershell.exe");
                    var useUserCombine = Expansion.UseUserCombine(paths.InstallDir);
                    if(!useUserCombine && id.Split('-').Contains("erte"))
                        await Task.Run(()=>Expansion.RepairTitleAnimation(paths.InstallDir,Expansion.Folder(paths.InstallDir,"erte")));
                    var script = Path.Combine(paths.InstallDir, "extensions", useUserCombine ? "Combine-User.ps1" : "Combine.ps1");
                    var combineArgs = $"-NoProfile -NonInteractive -ExecutionPolicy Bypass -File {Quote(script)} -Pack {id}";
                    if (useUserCombine) {
                        var gameDir = GameDir() ?? FindGameDir();
                        if (!string.IsNullOrEmpty(gameDir)) combineArgs += $" -Game {Quote(gameDir!)}";
                    }
                    var proc = LoggedLaunch.Start(exe, combineArgs, paths.InstallDir, logs);
                    var reader = new LaunchLogReader(Path.Combine(logs,"stdout.log"));
                    while (!proc.Completion.IsCompleted && !form.IsDisposed) {
                        await Task.WhenAny(proc.Completion,Task.Delay(1000));
                        foreach (var line in reader.Read()) {
                            if (form.IsDisposed) break;
                            ApplyPackLogLine(line);
                        }
                    }
                    await proc.Completion;
                    if (form.IsDisposed) return;
                    if (proc.ExitCode != 0 || !Expansion.Ready(paths.InstallDir,id))
                        throw new InvalidOperationException("请查看生成日志 " + logs);
                    await CleanExpansionsAsync(false);
                } catch (Exception ex) {
                    ModLogs.RecordFailure(logs,packStep,ex.Message);
                    if (!form.IsDisposed) Toast("合并失败，保留原选择。" + ex.Message,"error",9000);
                    return;
                } finally {
                    combining = "";
                    packStep = "";
                    packDetail = "";
                    packProgress = -1;
                    packStartedAt = 0;
                    if (!form.IsDisposed) PushExpansion();
                }
            }
            settings.ExpansionId = id;
            settings.ExpansionRoot = paths.InstallDir;
            settings.Save(paths.SettingsFile);
            PushExpansion();
            Toast("已保存，下次启动游戏生效","success");
        }

        TaskCompletionSource<string>? inheritanceAnswer;
        string inheritanceRequest = "";
        bool inheritanceVisible;

        async Task<(string data, LegacyInheritance.Target? target)?> ChooseLegacyAsync(string pack, string network, bool reopen)
        {
            if (!Expansion.IsMainProfile(pack) || (!reopen && settings.PreviousProfile == "none")) return ("", null);
            var accounts = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "EldenRing");
            var offer = await Task.Run(() => LegacyInheritance.Scan(paths.InstallDir, accounts, pack, network, reopen));
            if (form.IsDisposed) return null;
            if (!offer.Needed && !reopen) return ("", null);
            var folder = Expansion.Folder(paths.InstallDir,pack);
            var targets = await Task.Run(() => offer.Items.Count == 0 || LegacyInheritance.Supported(folder)
                ? null : LegacyInheritance.Targets(folder, network));
            if (form.IsDisposed) return null;
            var answer = new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
            inheritanceRequest = Guid.NewGuid().ToString("N");
            inheritanceAnswer = answer;
            inheritanceVisible = false;
            try {
                form.Post("game", "chooseLegacy", new { request = inheritanceRequest, items = offer.Items, targets, invalid = offer.Invalid,
                    shura = pack == Expansion.Shura, network = network == NetworkProfile.OnlineFix ? "Spacewar" : "Steam" });
                if (await Task.WhenAny(answer.Task, Task.Delay(10000)) != answer.Task && !inheritanceVisible)
                    throw new InvalidOperationException("继承界面未能打开，请更新启动器。");
                var choice = await answer.Task;
                if (choice == "skip") return ("", null);
                var parts = choice.Split(':');
                if (!int.TryParse(parts[0], out var i) || i < 0 || i >= offer.Items.Count) return null;
                if (targets == null) return (offer.Items[i].Data, null);
                if (parts.Length != 2 || !int.TryParse(parts[1],out var j) || j < 0 || j >= targets.Count) return null;
                return (offer.Items[i].Data, targets[j]);
            } finally { inheritanceAnswer = null; }
        }

        async Task LaunchAsync(bool lobbyHost = false, Func<bool>? prepare = null, bool reopen = false)
        {
            if (!CanPrepareLaunch() || !await EnsureMainAsync() || !CanPrepareLaunch()) return;
            var pack = settings.ExpansionId;
            var expanded = !string.IsNullOrEmpty(pack);
            if (expanded) Expansion.SyncCoreRuntime(paths.InstallDir, Log.Write);
            if (expanded && !Expansion.Ready(paths.InstallDir,pack)) { Toast("拓展包缺失或不完整，请重新转换或切回主包","error"); return; }
            var launchDir = expanded ? Expansion.Folder(paths.InstallDir,pack) : paths.InstallDir;
            launching = true;
            var lifetime = new LaunchLifetime();
            launchProgress = new LaunchProgress(); PushLaunchProgress();
            var logs = Path.Combine(paths.LaunchLogs, DateTime.Now.ToString("yyyyMMdd-HHmmss") + "-" + Guid.NewGuid().ToString("N").Substring(0, 8));
            var step = "preflight";
            try
            {
                var script = Path.Combine(paths.InstallDir,"Start-Tower.ps1");
                if (!File.Exists(script)) throw new FileNotFoundException("缺少 Start-Tower.ps1，请在设置 → 更新里「校验并修复文件」");
                var gameDir = GameDir() ?? FindGameDir() ?? ChooseGameDir(true);
                if (gameDir == null) return;
                if (expanded && Expansion.NeedsQualityRowRepair(launchDir))
                {
                    step = "quality";
                    var rtDir = Path.Combine(paths.InstallDir, "extensions", "runtime");
                    var converter = Path.Combine(rtDir, "TowerConverter.exe");
                    var qualityDll = Path.Combine(rtDir, "Quality.dll");
                    var defsDir = Path.Combine(paths.InstallDir, "extensions", "defs");
                    var weaponDef = Path.Combine(defsDir, "EquipParamWeapon.xml");
                    if (File.Exists(converter) && File.Exists(qualityDll) && File.Exists(weaponDef))
                    {
                        Toast(LauncherLanguage.Pick(
                            "检测到拓展包武器品质数据异常，正在自动原地修复（约 30 秒，无需重下）…",
                            "檢測到拓展包武器品質資料異常，正在自動原地修復（約 30 秒，無需重下）…",
                            "Detected inconsistent expansion weapon quality data; repairing in place (~30s, no re-download)…"),
                            "info", 8000);
                        var repairLogs = Path.Combine(paths.LaunchLogs, "repair-quality-" + DateTime.Now.ToString("yyyyMMdd-HHmmss"));
                        Directory.CreateDirectory(repairLogs);
                        var oldPath = Environment.GetEnvironmentVariable("PATH") ?? "";
                        var psi = new ProcessStartInfo
                        {
                            FileName = converter,
                            Arguments = $"run \"Quality.dll\" {Quote(launchDir)} {Quote(defsDir)} --repair",
                            WorkingDirectory = paths.InstallDir,
                            UseShellExecute = false,
                            CreateNoWindow = true,
                            RedirectStandardOutput = true,
                            RedirectStandardError = true,
                        };
                        psi.EnvironmentVariables["PATH"] = $"{gameDir};{rtDir};{oldPath}";
                        using var repairProc = Process.Start(psi) ?? throw new InvalidOperationException("无法启动 Quality.dll 修复工具");
                        var outTask = repairProc.StandardOutput.ReadToEndAsync();
                        var errTask = repairProc.StandardError.ReadToEndAsync();
                        await Task.Run(() => repairProc.WaitForExit());
                        var outText = await outTask;
                        var errText = await errTask;
                        try
                        {
                            File.WriteAllText(Path.Combine(repairLogs, "stdout.log"), outText, Encoding.UTF8);
                            File.WriteAllText(Path.Combine(repairLogs, "stderr.log"), errText, Encoding.UTF8);
                        }
                        catch (IOException) { }
                        if (repairProc.ExitCode != 0)
                        {
                            Log.Write($"拓展包原地修复失败（退出码 {repairProc.ExitCode}）：{errText.Trim()}（日志：{repairLogs}）");
                            Toast(LauncherLanguage.Pick(
                                $"拓展包自动修复失败（日志：{repairLogs}）",
                                $"拓展包自動修復失敗（日誌：{repairLogs}）",
                                $"Expansion auto-repair failed (log: {repairLogs})"),
                                "error", 9500);
                            return;
                        }
                        Log.Write($"拓展包原地修复完成：{pack} -> {outText.Trim().Replace("\r\n", " | ").Replace("\n", " | ")}");
                        Toast(LauncherLanguage.Pick(
                            "拓展包修复完成，正在启动游戏…",
                            "拓展包修復完成，正在啟動遊戲…",
                            "Expansion repaired, launching game…"),
                            "success", 5000);
                    }
                }
                ValidateNetwork(gameDir);
                var network = settings.Network;
                step = "inherit";
                var legacy = await ChooseLegacyAsync(pack, network, reopen);
                if (legacy == null || form.IsDisposed || GameRunning() || pack != settings.ExpansionId || network != settings.Network) return;
                step = "options";
                if (prepare != null && !prepare()) return;
                CloseLobby();
                if (!lobbyHost && File.Exists(LobbyFile)) File.Delete(LobbyFile);
                var options = TowerOptions.Read(OptionsFile);
                options.TryGetValue("dlc", out var dlcMode);
                if (string.Equals(dlcMode, "weapons", StringComparison.OrdinalIgnoreCase)) {
                    TowerOptions.Write(OptionsFile, "dlc", "none");
                    dlcMode = "none";
                }
                var dlcWarning = DlcLaunchCheck.Warning(gameDir, settings.Mode == HostSettings.Seamless, dlcMode);
                if (dlcWarning != null)
                {
                    var choice = MessageBox.Show(form, dlcWarning, LauncherLanguage.Pick("DLC 内容启动警告", "DLC 內容啟動警告", "DLC launch warning"), MessageBoxButtons.OKCancel,
                        MessageBoxIcon.Warning, MessageBoxDefaultButton.Button2);
                    Log.Write("DLC 启动警告：" + (choice == DialogResult.OK ? "用户确认继续" : "用户取消启动"));
                    if (choice != DialogResult.OK) return;
                }
                var errorFile = paths.LaunchErrorFile;
                if (File.Exists(errorFile)) File.Delete(errorFile);
                var mode = settings.Mode;
                Directory.CreateDirectory(logs);
                step = "prepare";
                var loader = expanded ? HostSettings.Me3 : settings.Loader;
                var arguments = $"-NoProfile -NonInteractive -ExecutionPolicy Bypass -File {Quote(script)} -Mode {mode} -Network {settings.Network} -Loader {loader} -GameDir {Quote(gameDir)} -ErrorFile {Quote(errorFile)}";
                if (expanded) arguments += $" -Expansion {pack}";
                arguments += $" -ExpansionVersion {LobbyVersion()}";
                var initialArguments = arguments + " -PreviousProfile none";
                Log.Write("开始游戏：" + initialArguments);
                var output = new LaunchLogReader(Path.Combine(logs, "stdout.log"));
                var runtime = mode == HostSettings.Seamless
                    ? Path.Combine(launchDir, "seamless-entry", NetworkProfile.Runtime(network)) : launchDir;
                var nativeLog = new LaunchLogReader(Path.Combine(runtime, "tower-preview.log"), true);
                var skipVision = false;
                if (ModLogs.OfferVisionRetry(runtime, Path.Combine(paths.InstallDir, "Tower-Loader.ps1"), plugins)) {
                    skipVision = MessageBox.Show(form, LauncherLanguage.Pick(
                        "上次启动时游戏发生异常，当时已加载 Souls Vision。要仅本次跳过它，排查插件冲突吗？\n\n选「否」将按原配置启动。插件设置不会改变。",
                        "上次啟動時遊戲發生異常，當時已載入 Souls Vision。要僅這次略過它，排查外掛衝突嗎？\n\n選「否」將依原設定啟動。外掛設定不會改變。",
                        "The game crashed during startup with Souls Vision loaded. Skip it for this launch to check for a conflict?\n\nChoose No to launch normally. Your plugin settings will stay unchanged."),
                        LauncherLanguage.Pick("启动异常排查", "啟動異常排查", "Startup troubleshooting"),
                        MessageBoxButtons.YesNo, MessageBoxIcon.Warning, MessageBoxDefaultButton.Button2) == DialogResult.Yes;
                    if (form.IsDisposed || GameRunning() || pack != settings.ExpansionId || network != settings.Network) return;
                    Log.Write(skipVision ? "本次启动跳过 Souls Vision" : "保留 Souls Vision 启动");
                }
                var powershell = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "WindowsPowerShell", "v1.0", "powershell.exe");
                var (payload, target) = legacy.Value;
                if (target != null) {
                    if (GameRunning() || pack != settings.ExpansionId || network != settings.Network) return;
                    step = "inherit";
                    LegacyInheritance.Import(launchDir,network,target,payload);
                    payload = "";
                    Toast(LauncherLanguage.Pick("局外养成已写入角色 ", "局外養成已寫入角色 ", "Progress imported to slot ") + target.slot,"success");
                }
                step = "powershell";
                if (!File.Exists(powershell)) throw new FileNotFoundException("找不到 Windows PowerShell，请检查系统组件 powershell.exe。");
                if (!Directory.Exists(launchDir)) throw new DirectoryNotFoundException("找不到启动目录，请校验并修复文件。");
                var process = LoggedLaunch.Start(powershell, initialArguments, launchDir, logs, payload, skipVision);
                step = "loader";
                launchWorker = (process.Id, process.StartTime.ToUniversalTime());
                var localAssets = expanded
                    ? pack == Expansion.Main && File.Exists(Path.Combine(paths.InstallDir, "asset-patches", "main", "index.json"))
                    : UsesLocalAssets();
                launchProgress.Set(localAssets ? "checking" : "starting", localAssets ? "正在检查本地资源" : "正在启动加载器");
                PushLaunchProgress();
                var launchWaitTicks = localAssets ? 3600 : 120;
                if (mode == HostSettings.Seamless && Seamless() is { } seamless && seamless.Installed && !seamless.Version().Verified)
                    Toast("这个无缝联机版本还没验证过：照常启动，联机复活修复会自动关闭；联机双方要用同一个版本", "warn", 8000);
                // The launch worker may outlive the game. It no longer owns the launch gate after handoff.
                for (var waited = 0; ; waited++)
                {
                    await Task.Delay(500);
                    foreach (var line in output.Read()) launchProgress.Output(line);
                    foreach (var line in nativeLog.Read()) launchProgress.Native(line);
                    if (process.HasExited && process.ExitCode != 0) break;
                    var seen = lifetime.GameSeen;
                    var observation = lifetime.Observe(GameRunning(), launchProgress.FrameReady, waited);
                    if (!seen && lifetime.GameSeen) {
                        launchProgress.GameDetected();
                        Log.Write("游戏已启动");
                    }
                    if (observation == LaunchObservation.Exited || observation == LaunchObservation.Failed) {
                        var failed = observation == LaunchObservation.Failed;
                        if (failed) ModLogs.RecordFailure(logs, "before-frame", $"elapsed_ticks={waited} loader={loader} pack={pack}");
                        launchProgress.End(failed ? "failed" : "cancelled", failed ? "游戏在画面就绪前退出" : "游戏已退出",
                            failed ? "请打开启动日志查看原因，可以重新启动" : "可以再次启动游戏");
                        Log.Write("游戏进程已退出，释放启动状态");
                        break;
                    }
                    if (observation == LaunchObservation.Ready) {
                        if (!launchProgress.Terminal) launchProgress.End("running", "游戏进程已启动", "尚未收到首帧信号，请查看游戏窗口；无需重复启动");
                        PushLaunchProgress();
                        Log.Write("启动已完成；后续重复启动检查以游戏进程为准");
                        if (settings.CloseExit) form.Close();
                        return;
                    }
                    PushLaunchProgress();
                    if (!lifetime.GameSeen && waited >= launchWaitTicks - 1) {
                        ModLogs.RecordFailure(logs, "timeout", $"elapsed_ticks={waited} loader={loader} pack={pack}");
                        Log.Write("等待游戏进程超时；后台日志：" + logs);
                        launchProgress.End("failed", "启动等待超时", "后台可能仍在准备资源，请打开日志查看详情"); PushLaunchProgress();
                        Toast(localAssets ? "本地资源准备或启动耗时过长，请查看后台日志" : "60 秒内未检测到游戏启动，请查看后台日志", "error", 0, "打开日志", "openLogs");
                        return;
                    }
                }
                if (process.HasExited && process.ExitCode != 0)
                {
                    await process.Completion;
                    var reason = LaunchResult.Summary(errorFile, logs, process.ExitCode);
                    ModLogs.RecordFailure(logs, "script", $"exit={process.ExitCode} loader={loader} pack={pack}\n{reason}");
                    Log.Write($"启动脚本退出码 {process.ExitCode}：{reason}");
                    launchProgress.End("failed", "启动失败", reason); PushLaunchProgress();
                    Toast("启动失败：" + reason, "error", 0, "打开日志", "openLogs");
                }
            }
            catch (Exception e) when (e is IOException || e is Win32Exception || e is UnauthorizedAccessException || e is InvalidOperationException)
            {
                Log.Write("启动失败：" + e);
                var reason = LaunchResult.Failure(e,step);
                ModLogs.RecordFailure(logs, step, $"{e.GetType().Name} hr={e.HResult:X8} pack={pack}\n{reason}");
                launchProgress.End("failed", "启动失败", reason); PushLaunchProgress();
                Toast("启动失败：" + reason, "error", 0, "打开日志", "openLogs");
            }
            finally {
                launching = false;
                if (lifetime.GameSeen) launchWorker = null;
                if (!launchProgress.Terminal) launchProgress.End("cancelled", "启动已结束", "可以查看日志或重新启动");
                PushLaunchProgress();
            }
        }

        bool UsesLocalAssets()
        {
            var mode = Path.Combine(paths.InstallDir, "asset-mode.txt");
            return File.Exists(mode) && File.ReadAllText(mode).Trim() == "local-v1";
        }

        bool LocalAssetPreparationBusy()
        {
            var path = Path.Combine(paths.InstallDir, "asset-patches", ".restore.lock");
            if (!File.Exists(path)) return false;
            try { using var guard = File.Open(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite); return false; }
            catch (IOException) { return true; }
        }

        static bool HasGame(string dir) => File.Exists(Path.Combine(dir, "eldenring.exe"));

        void ValidateNetwork(string gameDir)
        {
            try
            {
                settings.Network = NetworkProfile.Validate(gameDir);
            }
            catch (Exception e) when (e is IOException || e is UnauthorizedAccessException)
            {
                throw new InvalidOperationException("联机环境检查失败：" + e.Message, e);
            }
        }

        /// <summary>GamePath.txt 里记住的 Game 目录（和 Start-Tower.ps1 共用），失效了返回 null</summary>
        string GamePathFile => Path.Combine(paths.InstallDir, NetworkProfile.PathFile(settings.Network));
        string? GameDir()
        {
            try
            {
                if (!File.Exists(GamePathFile)) return null;
                var dir = File.ReadAllText(GamePathFile).Trim().Trim('"');
                return dir.Length > 0 && HasGame(dir) ? dir : null;
            }
            catch (IOException) { return null; }
            catch (ArgumentException) { return null; }
        }

        void SaveGameDir(string dir)
        {
            CloseLobby(); rooms.Clear();
            ValidateNetwork(dir);
            File.WriteAllText(GamePathFile, dir, new UTF8Encoding(true));
            PushValues(InstallState.Load(paths.InstallDir));
        }

        /// <summary>在 Steam 的各个库目录里找艾尔登法环，找到就记下来</summary>
        string? FindGameDir()
        {
            if (!(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam", "SteamPath", null) is string steam) || steam.Length == 0) return null;
            var libraries = new List<string> { steam };
            try
            {
                var folders = Path.Combine(steam, "steamapps", "libraryfolders.vdf");
                if (File.Exists(folders))
                    foreach (Match match in Regex.Matches(File.ReadAllText(folders), "\"path\"\\s+\"([^\"]+)\""))
                        libraries.Add(match.Groups[1].Value.Replace(@"\\", @"\"));
            }
            catch (IOException) { }
            foreach (var library in libraries)
            {
                try
                {
                    var dir = Path.GetFullPath(Path.Combine(library, "steamapps", "common", "ELDEN RING", "Game"));
                    if (!HasGame(dir)) continue;
                    SaveGameDir(dir);
                    Toast("已找到游戏目录：" + dir, "success", 5000);
                    return dir;
                }
                catch (ArgumentException) { }
            }
            return null;
        }

        string? ChooseGameDir(bool forLaunch = false)
        {
            if (launching && !forLaunch || GameRunning() || lobbyConnecting && !forLaunch) { Toast("请退出游戏并完成当前联机操作后再更换目录", "warn"); return null; }
            using var dialog = new FolderBrowserDialog { Description = NetworkProfile.Label(settings.Network) + LauncherLanguage.Pick("：选择 Game 文件夹（里面有 eldenring.exe）", "：選擇 Game 資料夾（裡面有 eldenring.exe）", ": Select the Game folder containing eldenring.exe"), ShowNewFolderButton = false };
            var current = GameDir();
            if (current != null) dialog.SelectedPath = current;
            while (dialog.ShowDialog(form) == DialogResult.OK)
            {
                var dir = dialog.SelectedPath;
                if (!HasGame(dir) && HasGame(Path.Combine(dir, "Game"))) dir = Path.Combine(dir, "Game");
                if (HasGame(dir)) { SaveGameDir(dir); return dir; }
                MessageBox.Show(form, LauncherLanguage.Pick("这个文件夹里没有 eldenring.exe。\n请选择游戏安装目录里的 Game 文件夹，例如：\n…\\steamapps\\common\\ELDEN RING\\Game", "這個資料夾裡沒有 eldenring.exe。\n請選擇遊戲安裝目錄裡的 Game 資料夾，例如：\n…\\steamapps\\common\\ELDEN RING\\Game", "eldenring.exe not found. Select the Game folder in your Elden Ring installation, for example …\\steamapps\\common\\ELDEN RING\\Game."),
                    MainForm.Title, MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }
            return null;
        }

        // ---------------- 本地功能 ----------------

        void OpenWiki()
        {
            OpenUrl("https://wiki.paper2gal.com");
        }

        public static void OpenUrl(string url)
        {
            if (!Uri.TryCreate(url, UriKind.Absolute, out var uri) || (uri.Scheme != Uri.UriSchemeHttps && uri.Scheme != Uri.UriSchemeHttp)) return;
            try { Process.Start(new ProcessStartInfo(uri.AbsoluteUri) { UseShellExecute = true })?.Dispose(); }
            catch (Win32Exception e) { Log.Write("打开网页失败：" + e.Message); }
        }

        static void OpenFolder(string dir) => Process.Start("explorer.exe", Quote(dir))?.Dispose();

        string? lastRecoveryBackup;

        void ScanMapSaves()
        {
            try
            {
                var result = SaveRecovery.Scan(paths.InstallDir);
                form.Post("recovery", "list", result);
            }
            catch (Exception e)
            {
                Log.Write("扫描地图卡档失败：" + e.Message);
                form.Post("recovery", "list", new SaveRecovery.ScanResult());
            }
        }

        void RepairMapSaveByPath(string? filePath)
        {
            if (string.IsNullOrWhiteSpace(filePath)) { ScanMapSaves(); return; }
            if (GameRunning() || launching || running != null || LocalAssetPreparationBusy())
            { Toast("请先退出游戏，并等待启动或更新任务结束后再修复。", "warn"); ScanMapSaves(); return; }
            try
            {
                var backup = SaveRecovery.Prepare(paths.InstallDir, filePath!, GameRunning);
                lastRecoveryBackup = backup;
                Log.Write("地图卡档修复暂存已创建，备份：" + backup);
                form.Post("app", "toast", new
                {
                    text = "已创建恢复暂存并自动备份。启动游戏后先单独读入该角色，在大赐福即可继续旅程。",
                    kind = "ok",
                    ms = 7500,
                    button = "打开备份",
                    then = "openRecoveryBackup"
                });
            }
            catch (Exception e)
            {
                Log.Write("地图卡档修复失败：" + e.Message);
                Toast("修复失败：" + e.Message, "error", 6000);
            }
            finally { ScanMapSaves(); }
        }

        void UndoMapSaveByPath(string? filePath)
        {
            if (string.IsNullOrWhiteSpace(filePath)) { ScanMapSaves(); return; }
            if (GameRunning() || launching || running != null || LocalAssetPreparationBusy())
            { Toast("请先退出游戏，再撤销恢复暂存。", "warn"); ScanMapSaves(); return; }
            try
            {
                SaveRecovery.Undo(paths.InstallDir, filePath!, GameRunning);
                Log.Write("已撤销地图卡档恢复暂存：" + filePath);
                Toast("已撤销该角色的恢复暂存。", "info");
            }
            catch (Exception e)
            {
                Log.Write("撤销地图卡档恢复暂存失败：" + e.Message);
                Toast("撤销失败：" + e.Message, "error", 6000);
            }
            finally { ScanMapSaves(); }
        }

        void OpenRecoveryBackup()
        {
            var dir = !string.IsNullOrEmpty(lastRecoveryBackup) && Directory.Exists(lastRecoveryBackup)
                ? lastRecoveryBackup!
                : Path.Combine(paths.InstallDir, "save-recovery-backups");
            Directory.CreateDirectory(dir);
            OpenFolder(dir);
        }

        void RepairMapSave()
        {
            if (GameRunning() || launching || running != null || LocalAssetPreparationBusy())
            { Toast("请先退出游戏，并等待启动或更新任务结束后再修复。", "warn"); return; }
            using var dialog = new OpenFileDialog { Title = LauncherLanguage.Pick("选择卡在地图界面的角色记录（tower-槽位-角色编号.json）", "選擇卡在地圖介面的角色記錄（tower-槽位-角色編號.json）", "Select the stuck character record (tower-slot-character.json)"),
                Filter = LauncherLanguage.Pick("爬塔角色记录|tower-*.json", "爬塔角色記錄|tower-*.json", "Tower character records|tower-*.json"), CheckFileExists = true,
                InitialDirectory = SaveRecovery.Folders(paths.InstallDir).Skip(1).FirstOrDefault(Directory.Exists) ?? paths.InstallDir };
            if (dialog.ShowDialog(form) != DialogResult.OK) return;
            if (MessageBox.Show(form, LauncherLanguage.Pick("将备份所选角色的爬塔记录，并将地图阶段的旅程转为暂存。\n下次请先单独读档，返回大赐福后选择继续旅程。\n\n不会清空角色或改写装备，也不会跳过房间。联机恢复需队友的旅程进度一致。\n此功能不能修复游戏线程卡死或资源加载故障。\n\n记录：", "將備份所選角色的爬塔記錄，並將地圖階段的旅程轉為暫存。\n下次請先單獨讀檔，返回大賜福後選擇繼續旅程。\n\n不會清空角色或改寫裝備，也不會跳過房間。聯機恢復需隊友的旅程進度一致。\n此功能不能修復遊戲執行緒卡死或資源載入故障。\n\n記錄：", "Back up the selected tower record and suspend this journey at map selection? Next time, load solo and resume at Roundtable Hold. Equipment and room progress are preserved. Co-op parties need matching progress. This cannot repair a frozen game thread or failed asset load. Record: ") + dialog.FileName,
                LauncherLanguage.Pick("修复地图卡档", "修復地圖卡檔", "Repair stuck map"), MessageBoxButtons.OKCancel, MessageBoxIcon.Information, MessageBoxDefaultButton.Button2) != DialogResult.OK) return;
            var backup = SaveRecovery.Prepare(paths.InstallDir, dialog.FileName, GameRunning);
            lastRecoveryBackup = backup;
            Log.Write("地图卡档修复暂存已创建，备份：" + backup);
            ScanMapSaves();
            MessageBox.Show(form, LauncherLanguage.Pick("已创建恢复暂存。请启动游戏，先单独读入对应角色，在大赐福继续旅程。\n\n备份位置：", "已建立恢復暫存。請啟動遊戲，先單獨讀入對應角色，在大賜福繼續旅程。\n\n備份位置：", "Recovery save created. Load the character solo and resume at Roundtable Hold. Backup: ") + backup,
                LauncherLanguage.Pick("恢复暂存已准备", "恢復暫存已準備", "Recovery save ready"), MessageBoxButtons.OK, MessageBoxIcon.Information);
            OpenFolder(backup);
        }

        void OpenLogs()
        {
            Directory.CreateDirectory(paths.LaunchLogs);
            var latestLog = ModLogs.LatestOperation(paths.LaunchLogs);
            OpenFolder(latestLog ?? paths.DataDir);
        }

        // ---------------- 崩溃转储 ----------------

        const string LocalDumpsKey = @"SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps";
        const long DumpWarnBytes = 1L << 30;
        bool dumpsChecked;
        bool cleaning;

        async Task CleanExpansionsAsync(bool manual, bool sources = false)
        {
            string T(string cn, string tw, string en) => LauncherLanguage.Pick(cn, tw, en);
            bool Busy() => form.IsDisposed || GameRunning() || ExpansionDedupe.Busy;
            if (cleaning || Busy() || LocalAssetPreparationBusy() || (manual && (lobbyConnecting || !CanPrepareLaunch())))
            {
                if (manual && !form.IsDisposed) Toast(T("请先退出游戏并等待当前任务完成", "請先退出遊戲並等待目前工作完成", "Close the game and wait for other tasks to finish."), "warn");
                return;
            }
            var root = paths.InstallDir;
            var reserve = combining == "" && running == null;
            cleaning = true;
            if (reserve) combining = "cleanup";
            try
            {
                if (manual) Toast(T("正在核对文件和共享空间…", "正在核對檔案和共用空間…", "Checking files and shared storage…"), "info");
                var plan = await Task.Run(() => ExpansionCleanup.Scan(root, sources, manual));
                if (form.IsDisposed || paths.InstallDir != root) return;
                if (plan.Count == 0 || (sources && plan.Bytes == 0))
                {
                    if (manual) Toast(sources
                        ? T("没有可释放的单包资源，或主包尚未通过检查", "沒有可釋放的單包資源，或主包尚未通過檢查", "No reclaimable source files or the merged pack is not ready.")
                        : T("没有过期缓存或可清理的旧组合包", "沒有過期快取或可清理的舊組合包", "No expired cache or unused legacy packs."), "info");
                    return;
                }
                if (manual)
                {
                    var names = string.Join("、", plan.Packs.Select(id => id == "convergence" ? T("法魂","法魂","Convergence") : id == "erte" ? "ERTE" : id));
                    var what = sources ? names + T(" 的单包资源。重建主包或首次生成剑心版时需重新下载缺少的组件。",
                        " 的單包資源。重建主包或首次產生劍心版時需重新下載缺少的元件。",
                        " source files. Rebuilding the main pack or creating Shura will require downloading missing components.")
                        : T("超过 24 小时的缓存和未使用的旧组合资源。", "超過 24 小時的快取和未使用的舊組合資源。", "Cache and unused legacy resources older than 24 hours. ") + names;
                    var size = Size(plan.Bytes);
                    var question = T($"将清理{what}\n\n预计释放 {size}。保留存档、迁移表和当前合并包。继续吗？",
                        $"將清理{what}\n\n預計釋放 {size}。保留存檔、遷移表和目前合併包。繼續嗎？",
                        $"Remove {what}\n\nEstimated savings: {size}. Saves, migration tables and current merged packs are kept. Continue?");
                    if (MessageBox.Show(form, question, T("清理无用资源","清理無用資源","Storage cleanup"),
                        MessageBoxButtons.OKCancel, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2) != DialogResult.OK) return;
                }
                var result = await Task.Run(() => plan.Apply(Busy));
                Log.Write($"Expansion cleanup: files={plan.Count}, freed={result.Freed}, skipped={result.Failed}");
                if (form.IsDisposed) return;
                if (manual || result.Freed > 0)
                {
                    var size = Size(result.Freed);
                    var skipped = result.Failed;
                    Toast(T($"已释放 {size}，跳过 {skipped} 个文件", $"已釋放 {size}，跳過 {skipped} 個檔案", $"Freed {size}, skipped {skipped} files."), skipped == 0 ? "success" : "warn");
                }
            }
            catch (Exception ex)
            {
                Log.Write("Expansion cleanup skipped: " + ex.Message);
                if (manual && !form.IsDisposed) Toast(T("文件有变化或被占用，请稍后重新扫描", "檔案有變化或被佔用，請稍後重新掃描", "Files changed or are busy. Scan again later."), "warn");
            }
            finally
            {
                cleaning = false;
                if (reserve) combining = "";
                if (manual && !form.IsDisposed) PushExpansion();
            }
        }

        bool dedupeChecked;

        async Task DedupeExpansionsOnStartupAsync()
        {
            try
            {
                // 等待主界面就绪后再静默执行，避免影响启动动画与首屏加载
                await Task.Delay(1500);
                if (form.IsDisposed || GameRunning() || installing || !string.IsNullOrEmpty(combining)) return;

                var result = await Task.Run(() => ExpansionDedupe.RunStartupIfNeeded(
                    paths.InstallDir,
                    () => form.IsDisposed || GameRunning() || installing || !string.IsNullOrEmpty(combining),
                    Log.Write));

                if (!form.IsDisposed && running == null && combining == "" && !launching && !lobbyConnecting)
                    await CleanExpansionsAsync(false);
                if (!form.IsDisposed && result.LinkedFiles > 0 && result.SavedBytes >= 10L * 1024 * 1024)
                {
                    var gb = result.SavedBytes / 1073741824.0;
                    Toast(LauncherLanguage.Pick(
                        $"已优化拓展包空间，释放 {gb:0.00} GB",
                        $"已最佳化拓展包空間，釋放 {gb:0.00} GB",
                        $"Optimized expansion storage, freed {gb:0.00} GB"), "success", 7000);
                }
            }
            catch (Exception ex)
            {
                Log.Write("启动时拓展包空间去重失败：" + ex.Message);
            }
        }

        /// <summary>LocalDumps 对 eldenring.exe 生效的 DumpType（专用键优先，其次全局键），和自定义的转储目录</summary>
        static (int? type, List<string> folders) DumpSettings()
        {
            int? type = null; var folders = new List<string>();
            try
            {
                using var root = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64);
                foreach (var name in new[] { LocalDumpsKey + @"\eldenring.exe", LocalDumpsKey })
                {
                    using var key = root.OpenSubKey(name);
                    if (key == null) continue;
                    if (type == null && key.GetValue("DumpType") is int t) type = t;
                    if (key.GetValue("DumpFolder") is string folder && folder.Length > 0) folders.Add(Environment.ExpandEnvironmentVariables(folder));
                }
            }
            catch (Exception) { }
            return (type, folders);
        }

        CrashDumps.Report ScanDumps()
        {
            var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            return CrashDumps.Scan(CrashDumps.Roots(local, GameDir()).Concat(DumpSettings().folders));
        }

        async Task CrashDumpsAsync(bool manual)
        {
            CrashDumps.Report report;
            try { report = await Task.Run(ScanDumps); }
            catch (Exception e) { if (manual) Toast("扫描崩溃转储失败：" + e.Message, "error", 6000); return; }
            var full = DumpSettings().type == 2;
            if (report.Files.Count == 0)
            {
                if (!manual) return;
                if (full) Toast("没有残留的崩溃转储，但 Windows 错误报告被设成了完整转储，游戏一崩就会写出几 GB 的文件", "warn", 0, "改为小转储", "crashDumpsFix");
                else Toast("没有发现法环的崩溃转储文件", "success");
                return;
            }
            if (!manual)
            {
                if (settings.AutoCleanDumps && !GameRunning())
                {
                    var toClean = CrashDumps.SmartFilter(report, DateTime.UtcNow);
                    if (toClean.Files.Count > 0)
                    {
                        (long freed, int failed) result;
                        try { result = await Task.Run(() => CrashDumps.Clean(toClean)); }
                        catch (Exception) { return; }
                        if (result.freed > 0)
                        {
                            var text = $"已自动清理法环崩溃转储，释放 {CrashDumps.Size(result.freed)}";
                            if (full) Toast(text + "。Windows 错误报告被设成了完整转储，建议改为小转储", "warn", 0, "改为小转储", "crashDumpsFix");
                            else Toast(text, "info", 5000);
                        }
                    }
                    return;
                }
                if (report.Bytes < DumpWarnBytes) return;
            }
            Toast($"发现 {report.Files.Count} 个法环崩溃转储（.dmp），共占用 {CrashDumps.Size(report.Bytes)}。它们只用于排查崩溃，可以安全删除",
                  report.Bytes >= DumpWarnBytes ? "warn" : "info", 0, "清理", "crashDumpsClean");
        }

        async Task CleanCrashDumpsAsync()
        {
            if (GameRunning()) { Toast("请先退出游戏再清理崩溃转储", "warn"); return; }
            (long freed, int failed) result;
            try { result = await Task.Run(() => CrashDumps.Clean(ScanDumps())); }
            catch (Exception e) { Toast("清理崩溃转储失败：" + e.Message, "error", 6000); return; }
            var text = $"已清理崩溃转储，释放 {CrashDumps.Size(result.freed)}" + (result.failed > 0 ? $"；{result.failed} 个文件被占用或没有权限，未删除" : "");
            if (DumpSettings().type == 2) Toast(text + "。Windows 错误报告被设成了完整转储，建议改为小转储，以后不再写出几 GB 的文件", "warn", 0, "改为小转储", "crashDumpsFix");
            else Toast(text, result.failed > 0 ? "warn" : "success", 6000);
        }

        /// <summary>只给 eldenring.exe 加专用 LocalDumps 键：小转储、最多 3 个，不改其他程序的设置。写 HKLM 需要管理员，会弹 UAC</summary>
        void FixDumpType()
        {
            var key = "HKLM\\" + LocalDumpsKey + "\\eldenring.exe";
            var command = $"/c reg add \"{key}\" /v DumpType /t REG_DWORD /d 1 /f /reg:64 && reg add \"{key}\" /v DumpCount /t REG_DWORD /d 3 /f /reg:64";
            try
            {
                using var process = Process.Start(new ProcessStartInfo("cmd.exe", command) { UseShellExecute = true, Verb = "runas", WindowStyle = ProcessWindowStyle.Hidden });
                process?.WaitForExit(15000);
                if (process != null && process.HasExited && process.ExitCode == 0 && DumpSettings().type == 1) Toast("已改为小转储：以后法环崩溃只会留下几 MB 的文件", "success", 6000);
                else Toast("没有改成功，请确认已允许管理员权限", "warn", 6000);
            }
            catch (Win32Exception) { Toast("已取消：修改 Windows 错误报告设置需要管理员权限", "info", 6000); }
            catch (Exception e) { Toast("修改转储设置失败：" + e.Message, "error", 6000); }
        }

        // ---------------- 关闭 eldenring.exe Windows DLL 并行加载（MaxLoaderThreads = 1） ----------------

        const string IfeoEldenRingKey = @"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\eldenring.exe";

        static int? LoaderThreadsSetting()
        {
            try
            {
                using var root = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64);
                using var key = root.OpenSubKey(IfeoEldenRingKey);
                if (key?.GetValue("MaxLoaderThreads") is int value) return value;
            }
            catch (Exception) { }
            return null;
        }

        /// <summary>仅为 eldenring.exe 写入 MaxLoaderThreads = 1，关闭 Windows 并行 DLL 加载（避免无 TLS 工作线程导致 me3_mod_host.dll / YAFSML 崩溃）。</summary>
        void FixLoaderThreads()
        {
            if (LoaderThreadsSetting() == 1)
            {
                Toast("eldenring.exe 已关闭 Windows 并行加载（MaxLoaderThreads = 1），无需重复设置", "info", 6000);
                return;
            }
            var key = "HKLM\\" + IfeoEldenRingKey;
            var command = $"/c reg add \"{key}\" /v MaxLoaderThreads /t REG_DWORD /d 1 /f /reg:64";
            try
            {
                using var process = Process.Start(new ProcessStartInfo("cmd.exe", command) { UseShellExecute = true, Verb = "runas", WindowStyle = ProcessWindowStyle.Hidden });
                process?.WaitForExit(15000);
                if (process != null && process.HasExited && process.ExitCode == 0 && LoaderThreadsSetting() == 1)
                {
                    Log.Write("已为 eldenring.exe 写入 IFEO MaxLoaderThreads = 1");
                    Toast("已为 eldenring.exe 关闭 Windows 并行加载（MaxLoaderThreads = 1），请重新启动游戏", "success", 7000);
                }
                else Toast("没有写入成功，请确认已允许管理员权限", "warn", 6000);
            }
            catch (Win32Exception) { Toast("已取消：写入 eldenring.exe 注册表项需要管理员权限", "info", 6000); }
            catch (Exception e) { Toast("写入并行加载修复项失败：" + e.Message, "error", 6000); }
        }

        /// <summary>仅删除 eldenring.exe 的 MaxLoaderThreads 键值，保留其他 IFEO 设置。</summary>
        void ResetLoaderThreads()
        {
            if (LoaderThreadsSetting() == null)
            {
                Toast("eldenring.exe 当前已是默认加载线程设置，无需恢复", "info", 6000);
                return;
            }
            var key = "HKLM\\" + IfeoEldenRingKey;
            var command = $"/c reg delete \"{key}\" /v MaxLoaderThreads /f /reg:64";
            try
            {
                using var process = Process.Start(new ProcessStartInfo("cmd.exe", command) { UseShellExecute = true, Verb = "runas", WindowStyle = ProcessWindowStyle.Hidden });
                process?.WaitForExit(15000);
                if (process != null && process.HasExited && process.ExitCode == 0 && LoaderThreadsSetting() == null)
                {
                    Log.Write("已删除 eldenring.exe 的 IFEO MaxLoaderThreads");
                    Toast("已恢复 eldenring.exe 的默认加载线程设置", "success", 6000);
                }
                else Toast("没有恢复成功，请确认已允许管理员权限", "warn", 6000);
            }
            catch (Win32Exception) { Toast("已取消：修改注册表项需要管理员权限", "info", 6000); }
            catch (Exception e) { Toast("恢复加载线程设置失败：" + e.Message, "error", 6000); }
        }

        string? ReadFeedbackUrl()
        {
            var env = Environment.GetEnvironmentVariable("ERDTREE_TOWER_FEEDBACK_URL");
            if (!string.IsNullOrWhiteSpace(env) && Uri.TryCreate(env!.Trim(), UriKind.Absolute, out var envUri) &&
                (envUri.Scheme == Uri.UriSchemeHttps || envUri.Scheme == Uri.UriSchemeHttp))
                return envUri.AbsoluteUri;
            try
            {
                if (!File.Exists(paths.SourcesFile)) return null;
                using var doc = JsonDocument.Parse(File.ReadAllText(paths.SourcesFile));
                var url = Text(doc.RootElement, "feedbackUrl").Trim();
                if (url.Length > 0 && Uri.TryCreate(url, UriKind.Absolute, out var uri) && uri.Scheme == Uri.UriSchemeHttps)
                    return uri.AbsoluteUri;
            }
            catch { }
            return null;
        }

        void OpenFeedbackFile(string? filePath)
        {
            var feedbackDir = Path.GetFullPath(Path.Combine(paths.DataDir, "Feedback"));
            if (!string.IsNullOrWhiteSpace(filePath))
            {
                var full = Path.GetFullPath(filePath!);
                if (full.StartsWith(feedbackDir, StringComparison.OrdinalIgnoreCase) && File.Exists(full))
                {
                    try { Process.Start("explorer.exe", "/select," + Quote(full))?.Dispose(); return; }
                    catch (Win32Exception) { }
                }
            }
            Directory.CreateDirectory(feedbackDir);
            OpenFolder(feedbackDir);
        }

        /// <summary>和 tools/feedback-worker/worker.js 的 MAX_ZIP_BYTES 一致</summary>
        const long FeedbackZipLimit = 4 * 1024 * 1024;

        async Task SubmitFeedbackAsync(JsonElement data)
        {
            if (exportingFeedback)
            {
                form.Post("feedback", "result", new { ok = false, error = "正在处理上一次反馈，请稍候" });
                return;
            }
            var description = Text(data, "description").Trim();
            var qq = Text(data, "qq").Trim();
            var rawIssue = Text(data, "issueNumber").Trim().TrimStart('#');
            int issueNumber = 0;
            if (!string.IsNullOrEmpty(rawIssue))
            {
                if (!int.TryParse(rawIssue, out issueNumber) || issueNumber <= 0 || issueNumber > 999999)
                {
                    form.Post("feedback", "result", new { ok = false, error = "关联反馈编号格式无效，请填写纯数字（如 31）或留空新建" });
                    return;
                }
            }
            var includeLogs = !(data.ValueKind == JsonValueKind.Object && data.TryGetProperty("includeLogs", out var inc) && inc.ValueKind == JsonValueKind.False);
            var localOnly = data.ValueKind == JsonValueKind.Object && data.TryGetProperty("localOnly", out var loc) && loc.ValueKind == JsonValueKind.True;
            if (issueNumber > 0)
            {
                if (string.IsNullOrWhiteSpace(description)) description = "联机队友补充日志";
            }
            else if (description.Length < 4)
            {
                form.Post("feedback", "result", new { ok = false, error = "请填写至少 4 个字的具体问题描述" });
                return;
            }

            exportingFeedback = true;
            try
            {
                form.Post("feedback", "progress", new { percent = 18, stage = localOnly ? "正在打包脱敏日志…" : "正在脱敏并打包近期游戏日志…" });
                var state = InstallState.Load(paths.InstallDir);
                var modVer = state == null ? "unknown" : Label(state) + " (v" + state.Version + ")";
                var versionTag = state == null ? "unknown" : Label(state);
                var envSummary =
                    $"Mod: {modVer}\r\n" +
                    $"Launcher: {LauncherVersionLabel(state)}\r\n" +
                    $"Loader: {settings.Loader}\r\n" +
                    $"Network: {NetworkProfile.Label(settings.Network)}\r\n" +
                    $"Expansion: {(string.IsNullOrEmpty(settings.ExpansionId) ? "base" : settings.ExpansionId)}";

                var endpoint = localOnly ? null : ReadFeedbackUrl();
                var pkg = await Task.Run(() =>
                    ModLogs.ExportFeedback(paths.InstallDir, Path.Combine(paths.DataDir, "Feedback"), envSummary, description, qq, includeLogs,
                        endpoint == null ? 0 : FeedbackZipLimit, paths.LaunchLogs));

                if (string.IsNullOrEmpty(endpoint))
                {
                    form.Post("feedback", "progress", new { percent = 100, stage = "本地反馈包已生成" });
                    if (localOnly && !string.IsNullOrEmpty(pkg.ZipPath))
                    {
                        try { Process.Start("explorer.exe", "/select," + Quote(pkg.ZipPath!))?.Dispose(); } catch (Win32Exception) { }
                    }
                    form.Post("feedback", "result", new
                    {
                        ok = true,
                        localOnly = true,
                        unconfigured = !localOnly,
                        localPath = pkg.ZipPath ?? ""
                    });
                    return;
                }

                form.Post("feedback", "progress", new { percent = 46, stage = "正在上传反馈与日志包…" });
                string bundleBase64 = "";
                if (!string.IsNullOrEmpty(pkg.ZipPath) && File.Exists(pkg.ZipPath!))
                {
                    // 打包时已按 FeedbackZipLimit 截短；万一仍超限，由服务器报错，不悄悄丢掉日志
                    bundleBase64 = Convert.ToBase64String(File.ReadAllBytes(pkg.ZipPath!));
                }

                var jsonPayload = JsonSerializer.Serialize(new
                {
                    description,
                    qq,
                    issueNumber = issueNumber > 0 ? issueNumber : (int?)null,
                    version = versionTag,
                    env = pkg.InfoText,
                    crashTrace = pkg.CrashPreview,
                    bundleBase64
                });
                using var jsonContent = new StringContent(jsonPayload, Encoding.UTF8, "application/json");
                using var cts = new CancellationTokenSource(TimeSpan.FromSeconds(30));
                using var response = await workshopHttp.PostAsync(endpoint, jsonContent, cts.Token);
                form.Post("feedback", "progress", new { percent = 92, stage = "正在确认提交结果…" });
                var body = await response.Content.ReadAsStringAsync();
                string? ticketId = null;
                string? serverErr = null;
                bool appended = false;
                try
                {
                    using var doc = JsonDocument.Parse(body);
                    if (doc.RootElement.TryGetProperty("id", out var idEl) && idEl.ValueKind == JsonValueKind.String)
                        ticketId = idEl.GetString();
                    if (doc.RootElement.TryGetProperty("error", out var errEl) && errEl.ValueKind == JsonValueKind.String)
                        serverErr = errEl.GetString();
                    if (doc.RootElement.TryGetProperty("appended", out var appEl) && appEl.ValueKind == JsonValueKind.True)
                        appended = true;
                }
                catch { }

                if (response.IsSuccessStatusCode && !string.IsNullOrEmpty(ticketId))
                {
                    Log.Write($"玩家反馈已上传：{ticketId}（appended={appended}），本地备份：{pkg.ZipPath}");
                    form.Post("feedback", "result", new { ok = true, id = ticketId, appended, localPath = pkg.ZipPath ?? "" });
                }
                else
                {
                    var errMsg = !string.IsNullOrWhiteSpace(serverErr) ? serverErr : $"上传失败（HTTP {(int)response.StatusCode}）";
                    Log.Write("玩家反馈上传失败：" + errMsg);
                    form.Post("feedback", "result", new { ok = false, error = errMsg, localPath = pkg.ZipPath ?? "" });
                }
            }
            catch (TaskCanceledException)
            {
                form.Post("feedback", "result", new { ok = false, error = "上传超时，请检查网络或改为本地导出" });
            }
            catch (Exception e)
            {
                Log.Write("提交反馈异常：" + e.Message);
                form.Post("feedback", "result", new { ok = false, error = "上传失败：" + e.Message });
            }
            finally { exportingFeedback = false; }
        }

        bool exportingFeedback;
        async Task ExportFeedbackAsync()
        {
            if(exportingFeedback)return;
            exportingFeedback=true;
            try
            {
                Toast("正在整理游戏日志…");
                var path=await Task.Run(()=>
                {
                    var state=InstallState.Load(paths.InstallDir);
                    var version=state==null?"unknown":Label(state)+" (v"+state.Version+")";
                    return ModLogs.Export(paths.InstallDir,Path.Combine(paths.DataDir,"Feedback"),
                        $"Mod: {version}\r\nLauncher: {LauncherVersionLabel(state)}",paths.LaunchLogs);
                });
                if(path==null){Toast("未找到游戏日志，请进入游戏后再试","warn",6000);return;}
                try {Process.Start("explorer.exe","/select,"+Quote(path))?.Dispose();}
                catch(Win32Exception){Toast("反馈包已保存到 "+path,"info",0);return;}
                Toast("反馈包已生成，请将选中的 ZIP 和问题描述发给作者","success",8000);
            }
            catch(Exception e)
            {
                Log.Write("导出反馈包失败："+e.Message);
                Toast("导出失败，请检查日志文件权限和磁盘空间后重试","error",7000);
            }
            finally {exportingFeedback=false;}
        }

        void OpenModLogs()
        {
            var file=ModLogs.Latest(paths.InstallDir);
            if(file!=null)Process.Start("explorer.exe","/select,"+Quote(file))?.Dispose();
            else {OpenFolder(paths.InstallDir);Toast("尚未生成 tower-preview.log，已打开 Mod 目录；启动游戏后会生成日志", "info", 6000);}
        }

        List<HistoryEntry> SavedHistory()
        {
            var rows=new List<HistoryEntry>();
            foreach(var file in new[]{Path.Combine(paths.UiDir,"release-history.json"),Path.Combine(paths.DataDir,"release-history.json")})
            {
                try {if(File.Exists(file))rows=ReleaseHistory.Merge(rows,ReleaseHistory.ParseGitHub(File.ReadAllText(file)));}
                catch(Exception e) when(e is IOException||e is UnauthorizedAccessException||e is JsonException||e is InvalidOperationException){Log.Write("读取更新历史失败："+e.Message);}
            }
            return rows;
        }

        void PushHistory(List<HistoryEntry> rows,string status,bool loading)
        {
            var installed = InstallState.Load(paths.InstallDir);
            form.Post("app","releaseHistory",new {status,loading,items=rows.Select(r=>new {tag=r.Tag,title=r.Title,notes=r.Notes,date=r.PublishedAt,
                canRollback=installed != null && Regex.IsMatch(r.Tag,"^v[1-9][0-9]*$") && int.TryParse(r.Tag.Substring(1),out var build) && build < installed.Version,
                current=r.Tag=="v"+installed?.Version,url=Repo+"/releases/tag/"+Uri.EscapeDataString(r.Tag)})});
        }

        async Task HistoryAsync()
        {
            if(historyLoading){PushHistory(SavedHistory(),"正在刷新历史记录…",true);return;}
            historyLoading=true;
            var rows=SavedHistory();
            PushHistory(rows,"正在刷新历史记录…",true);
            try
            {
                using var cancel=new CancellationTokenSource(TimeSpan.FromSeconds(15));
                using var response=await http.GetAsync("https://api.github.com/repos/tamikip/erdtree-tower/releases?per_page=100",cancel.Token);
                response.EnsureSuccessStatusCode();
                var json=await response.Content.ReadAsStringAsync();
                rows=ReleaseHistory.Merge(rows,ReleaseHistory.ParseGitHub(json));
                try {File.WriteAllText(Path.Combine(paths.DataDir,"release-history.json"),json,new UTF8Encoding(false));}
                catch(Exception e) when(e is IOException||e is UnauthorizedAccessException){Log.Write("保存更新历史缓存失败："+e.Message);}
                PushHistory(rows,"已刷新 · 最近 100 条发布及随包历史",false);
            }
            catch(Exception e) when(e is HttpRequestException||e is OperationCanceledException||e is JsonException||e is InvalidOperationException)
            {
                Log.Write("刷新更新历史失败："+e.Message);
                PushHistory(rows,rows.Count>0?"在线刷新失败，正在显示本地历史记录":"暂时无法获取记录，请稍后重试或查看发布页",false);
            }
            finally {historyLoading=false;}
        }

        string PackageDocument(string name, string legacy)
        {
            var document = Path.Combine(paths.InstallDir, "docs", name);
            return File.Exists(document) ? document : Path.Combine(paths.InstallDir, legacy);
        }

        static void OpenDocument(string path, string fallbackUrl)
        {
            if (File.Exists(path)) Process.Start("notepad.exe", Quote(path))?.Dispose();
            else OpenUrl(fallbackUrl);
        }

        /// <summary>按 Windows 命令行规则给一个参数加引号（引号前的反斜杠要成对）</summary>
        static string Quote(string argument)
        {
            var quoted = new StringBuilder("\"");
            var slashes = 0;
            foreach (var c in argument)
            {
                if (c == '\\') { slashes++; continue; }
                quoted.Append('\\', c == '"' ? slashes * 2 + 1 : slashes).Append(c);
                slashes = 0;
            }
            return quoted.Append('\\', slashes * 2).Append('"').ToString();
        }

        static string Describe(Exception e) => e switch
        {
            TaskCanceledException _ => "网络超时，请稍后重试",
            HttpRequestException _ => "网络连接失败：" + (e.InnerException?.Message ?? e.Message),
            UnauthorizedAccessException _ => "没有写入权限（模组不要放在 Program Files 这类需要管理员权限的目录）：" + e.Message,
            _ => e.Message,
        };

        static string Size(long bytes)
        {
            if (bytes < 1024 * 1024) return $"{(bytes + 1023) / 1024} KB";
            if (bytes < 1024L * 1024 * 1024) return $"{bytes / 1024.0 / 1024:0.0} MB";
            return $"{bytes / 1024.0 / 1024 / 1024:0.00} GB";
        }
    }
}
