using System;
using System.IO;
using System.Text.Json;

namespace Tower.Launcher
{
    /// <summary>宿主要用到的设置（启动模式、下载线路、自动检查更新、启动后关闭）。界面上的值由宿主推送，以这里为准。</summary>
    sealed class HostSettings
    {
        public const string Solo = "Solo", Seamless = "Seamless";
        public const string Me3 = "ME3", Yafsml = "YAFSML";
        public const string Auto = "auto", GitHubFirst = "github", GitCodeFirst = "gitcode";

        public string Mode { get => Seamless; set { } }
        public string Network { get; set; } = NetworkProfile.Steam;
        public bool NetworkUnlocked { get; set; }
        public string Loader { get; set; } = Me3;
        /// <summary>优先走哪条下载线路（另一条兜底）</summary>
        public string Route { get; set; } = Auto;
        /// <summary>更新通道：stable 正式版；beta 抢先测试版（测试版比正式版新时更新到测试版）</summary>
        public string Channel { get; set; } = Tower.Update.Channels.Stable;
        [System.Text.Json.Serialization.JsonIgnore] public bool Beta => Channel == Tower.Update.Channels.Beta;
        public bool AutoCheck { get; set; } = true;
        public bool AutoCleanDumps { get; set; } = true;
        public string ExpansionId { get; set; } = "";
        public string PreviousProfile { get; set; } = "";
        public string ExpansionRoot { get; set; } = "";
        public bool CloseExit { get; set; }
        public string LauncherLanguage { get; set; } = "自动 / Auto";
        public string WindowSize { get; set; } = LauncherWindowSize.Default;

        public static HostSettings Load(string path)
        {
            try
            {
                if (File.Exists(path))
                {
                    var settings = JsonSerializer.Deserialize<HostSettings>(File.ReadAllText(path)) ?? new HostSettings();
                    settings.Network = NetworkProfile.Normalize(settings.Network);
                    if (settings.Loader != Yafsml) settings.Loader = Me3;
                    if (settings.Route != GitHubFirst && settings.Route != GitCodeFirst) settings.Route = Auto;
                    if (settings.Channel != Tower.Update.Channels.Beta) settings.Channel = Tower.Update.Channels.Stable;
                    settings.WindowSize = LauncherWindowSize.Normalize(settings.WindowSize);
                    return settings;
                }
            }
            catch (JsonException) { }
            catch (IOException) { }
            return new HostSettings();
        }

        public void Save(string path)
        {
            try { File.WriteAllText(path, JsonSerializer.Serialize(this)); }
            catch (IOException e) { Log.Write("保存设置失败：" + e.Message); }
            catch (UnauthorizedAccessException e) { Log.Write("保存设置失败：" + e.Message); }
        }
    }
}
