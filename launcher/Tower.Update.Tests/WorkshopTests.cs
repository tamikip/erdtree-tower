using System;
using System.IO;
using System.IO.Compression;
using Tower.Update;
using Xunit;

namespace Tower.Update.Tests
{
    public class WorkshopTests
    {
        [Fact]
        public void Plugin_labels_survive_offline_and_old_records_keep_their_installed_version()
        {
            var root = Directory.CreateTempSubdirectory();
            try
            {
                var dll = Path.Combine(root.FullName, "gambler_class_plugin.dll");
                File.WriteAllText(dll, "fixture");
                var ws = new Workshop(root.FullName);
                var path = ws.InstallLocalAsset("tyh050828/erdtree-tower-gambler", "1.0.1", dll).Single();
                var row = ws.PluginList().Single();
                Assert.Equal("赌徒职业扩展", row.Name);
                Assert.Equal(path, row.Path);
                Assert.Equal("1.0.1", row.Version);
                new Plugins(root.FullName).SetEnabled(path,false);
                ws.CacheMetadata(new[]{new Workshop.ModInfo {Repo=row.Repo, Name="作者命名", Author="Alice", Version="2.0", HasManifest=true}});
                row = new Workshop(root.FullName).PluginList().Single();
                Assert.Equal("作者命名", row.Name);
                Assert.Equal("Alice", row.Author);
                Assert.Equal("1.0.1", row.Version);
                Assert.False(row.Enabled);
                var local = Directory.CreateDirectory(Path.Combine(root.FullName,"local"));
                File.Copy(dll,Path.Combine(local.FullName,"gambler_class_plugin.dll"));
                File.WriteAllText(Path.Combine(local.FullName,Workshop.ManifestFile),"""{"name":"本地同名 DLL","version":"3.0"}""");
                new Plugins(root.FullName).AddFolder(local.FullName);
                var manual=ws.PluginList().Single(p=>p.Repo=="");
                Assert.Equal("本地同名 DLL",manual.Name);
                Assert.Equal("3.0",manual.Version);
            }
            finally {root.Delete(true);}
        }
        [Fact]
        public void ParseSearchResponse_FiltersToActiveReposWithTowerTopic()
        {
            var json = @"{
                ""items"": [
                    { ""full_name"": ""alice/storm-embers"", ""name"": ""storm-embers"", ""description"": ""New embers"", ""default_branch"": ""main"", ""stargazers_count"": 42, ""html_url"": ""https://github.com/alice/storm-embers"", ""archived"": false, ""owner"": { ""login"": ""alice"" }, ""topics"": [""elden-ring"", ""erdtree-tower-mod""] },
                    { ""full_name"": ""bob/archived-mod"", ""name"": ""archived-mod"", ""archived"": true, ""owner"": { ""login"": ""bob"" }, ""topics"": [""erdtree-tower-mod""] },
                    { ""full_name"": ""carol/unrelated"", ""name"": ""unrelated"", ""archived"": false, ""owner"": { ""login"": ""carol"" }, ""topics"": [""elden-ring""] }
                ]
            }";
            var mods = Workshop.ParseSearchResponse(json);
            Assert.Single(mods);
            Assert.Equal("alice/storm-embers", mods[0].Repo);
            Assert.Equal("alice", mods[0].Author);
            Assert.Equal(42, mods[0].Stars);
        }

        [Fact]
        public void ParseManifest_And_PickReleaseAsset_EnforceAllowlist()
        {
            var manifest = Workshop.ParseManifest(@"{ ""id"": ""alice.storm"", ""name"": ""风暴余烬"", ""version"": ""1.2.0"", ""scope"": ""gameplay"", ""api_version"": 1, ""asset"": ""storm.zip"" }");
            Assert.NotNull(manifest);
            Assert.Equal("alice.storm", manifest!.Id);
            Assert.Equal("gameplay", manifest.Scope);
            Assert.Equal("storm.zip", manifest.Asset);

            var release = @"{
                ""tag_name"": ""v1.2.0"",
                ""assets"": [
                    { ""name"": ""evil.dll"", ""browser_download_url"": ""https://evil.example.com/evil.dll"" },
                    { ""name"": ""storm.zip"", ""browser_download_url"": ""https://github.com/alice/storm-embers/releases/download/v1.2.0/storm.zip"" }
                ]
            }";
            var (tag, name, url) = Workshop.PickReleaseAsset(release, manifest.Asset);
            Assert.Equal("v1.2.0", tag);
            Assert.Equal("storm.zip", name);
            Assert.StartsWith("https://github.com/", url);
            Assert.False(Workshop.IsAllowedDownloadUrl("http://github.com/a/b.dll"));
            Assert.False(Workshop.IsAllowedDownloadUrl("https://evil.example.com/a.dll"));
        }

        [Fact]
        public void InstallLocalAsset_And_Uninstall_RoundTripWithPlugins()
        {
            var root = Path.Combine(Path.GetTempPath(), "tower-ws-test-" + Guid.NewGuid().ToString("N"));
            var staging = Path.Combine(root, "staging");
            Directory.CreateDirectory(staging);
            try
            {
                var dll = Path.Combine(staging, "hello_ember.dll");
                File.WriteAllBytes(dll, new byte[] { 0x4D, 0x5A, 0x90, 0x00 });
                var zip = Path.Combine(staging, "hello_ember.zip");
                using (var archive = ZipFile.Open(zip, ZipArchiveMode.Create))
                {
                    archive.CreateEntryFromFile(dll, "hello_ember/hello_ember.dll");
                }

                var ws = new Workshop(root);
                var installed = ws.InstallLocalAsset("alice/storm-embers", "1.2.0", zip);
                Assert.Single(installed);
                var map = ws.LoadInstalled();
                Assert.True(map.ContainsKey("alice/storm-embers"));
                Assert.Equal("1.2.0", map["alice/storm-embers"].Version);

                ws.Uninstall("alice/storm-embers");
                Assert.Empty(ws.LoadInstalled());
                Assert.Empty(new Plugins(root).List());
            }
            finally
            {
                if (Directory.Exists(root)) Directory.Delete(root, true);
            }
        }

        [Fact]
        public void ParseTopicHtml_ExtractsValidReposAndDeduplicates()
        {
            var html = @"
                <h3><a href=""/topics/erdtree-tower-mod"">topic</a></h3>
                <h3><a href=""/login"">login</a></h3>
                <h3><a href=""/alice/storm-embers"">storm-embers</a></h3>
                <h3><a href=""/alice/storm-embers"">storm-embers dup</a></h3>
                <h3><a href=""/bob/forks"">not a repo</a></h3>
                <h3 class=""f3""><a href=""/tyh050828/erdtree-tower-gambler"">gambler</a></h3>";
            var mods = Workshop.ParseTopicHtml(html);
            Assert.Equal(2, mods.Count);
            Assert.Equal("alice/storm-embers", mods[0].Repo);
            Assert.Equal("alice", mods[0].Author);
            Assert.Equal("storm-embers", mods[0].Name);
            Assert.Equal("main", mods[0].DefaultBranch);
            Assert.Equal("https://github.com/alice/storm-embers", mods[0].HtmlUrl);
            Assert.Equal("tyh050828/erdtree-tower-gambler", mods[1].Repo);
        }

        [Fact]
        public void PickReleaseAssetFromHtml_PrefersNamedAssetThenZip()
        {
            var html = @"
                <a href=""/alice/storm/releases/download/v1.2.0/notes.txt"">notes</a>
                <a href=""/alice/storm/releases/download/v1.2.0/storm.dll"">dll</a>
                <a href=""/alice/storm/releases/download/v1.2.0/storm.zip"">zip</a>
                <a href=""/alice/storm/releases/download/v1.2.0/custom.dll"">custom</a>";
            var (t1, n1, u1) = Workshop.PickReleaseAssetFromHtml(html, "v1.2.0", "custom.dll");
            Assert.Equal("v1.2.0", t1);
            Assert.Equal("custom.dll", n1);
            Assert.Equal("https://github.com/alice/storm/releases/download/v1.2.0/custom.dll", u1);

            var (t2, n2, u2) = Workshop.PickReleaseAssetFromHtml(html, "v1.2.0");
            Assert.Equal("v1.2.0", t2);
            Assert.Equal("storm.zip", n2);
            Assert.True(Workshop.IsAllowedDownloadUrl(u2));
        }
    }
}
