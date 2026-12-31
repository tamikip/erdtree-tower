param(
    [Parameter(Mandatory)][string]$BaseAssets,
    [Parameter(Mandatory)][string]$ExpRoot,
    [Parameter(Mandatory)][string]$TargetAssets
)

$ErrorActionPreference = 'SilentlyContinue'
if (!(Test-Path -LiteralPath $TargetAssets -PathType Container)) { return }

if (-not ('TowerAssetDedupe' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Collections.Generic;
public static class TowerAssetDedupe {
    [StructLayout(LayoutKind.Sequential)]
    struct BY_HANDLE_FILE_INFORMATION {
        public uint FileAttributes;
        public System.Runtime.InteropServices.ComTypes.FILETIME CreationTime;
        public System.Runtime.InteropServices.ComTypes.FILETIME LastAccessTime;
        public System.Runtime.InteropServices.ComTypes.FILETIME LastWriteTime;
        public uint VolumeSerialNumber;
        public uint FileSizeHigh;
        public uint FileSizeLow;
        public uint NumberOfLinks;
        public uint FileIndexHigh;
        public uint FileIndexLow;
    }
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr CreateFileW(string p, uint acc, uint share, IntPtr sa, uint disp, uint flags, IntPtr tmpl);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool GetFileInformationByHandle(IntPtr h, out BY_HANDLE_FILE_INFORMATION info);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool CreateHardLinkW(string dst, string src, IntPtr sa);

    static ulong FileId(string path) {
        IntPtr h = CreateFileW(path, 0, 7, IntPtr.Zero, 3, 0x02000000, IntPtr.Zero);
        if (h == new IntPtr(-1)) return 0;
        try {
            BY_HANDLE_FILE_INFORMATION info;
            return GetFileInformationByHandle(h, out info) ? (((ulong)info.FileIndexHigh << 32) | info.FileIndexLow) : 0;
        } finally { CloseHandle(h); }
    }
    static string Sha256(string path) {
        using (var sha = SHA256.Create())
        using (var fs = File.OpenRead(path)) {
            return BitConverter.ToString(sha.ComputeHash(fs)).Replace("-", "");
        }
    }
    static readonly HashSet<string> Allowed = new HashSet<string>(StringComparer.OrdinalIgnoreCase) {
        ".dcx",".tpfbdt",".tpfbhd",".rgba",".dds",".png",".mp3",".wem",".bnk",".hks",".hkx",".gfx",".tpf",".flver",".wav",".otf"
    };
    static bool PlainDirectory(string path) {
        return Directory.Exists(path) && (File.GetAttributes(path) & FileAttributes.ReparsePoint) == 0;
    }
    static void CleanRosterCopies(string expRoot, string targetAssets) {
        var assets = new DirectoryInfo(targetAssets);
        var pack = assets.Parent;
        if (assets.Name != "scene-assets" || pack == null || pack.Parent == null ||
            !pack.Parent.FullName.Equals(new DirectoryInfo(expRoot).FullName, StringComparison.OrdinalIgnoreCase) ||
            !PlainDirectory(expRoot) || !PlainDirectory(pack.FullName) || !PlainDirectory(assets.FullName)) return;
        string temp = Path.Combine(pack.FullName, ".convergence-bosses");
        if (!PlainDirectory(temp)) return;
        int removed = 0;
        foreach (string part in new[] { "chr", "script" }) {
            string src = Path.Combine(temp, part), dst = Path.Combine(assets.FullName, part);
            if (!PlainDirectory(src) || !PlainDirectory(dst)) continue;
            foreach (var file in new DirectoryInfo(src).EnumerateFiles("*.dcx")) {
                var installed = new FileInfo(Path.Combine(dst, file.Name));
                if (!installed.Exists || file.Length != installed.Length ||
                    ((file.Attributes | installed.Attributes) & FileAttributes.ReparsePoint) != 0) continue;
                if (Sha256(file.FullName) != Sha256(installed.FullName)) continue;
                file.Delete();
                removed++;
            }
        }
        if (removed > 0) Console.WriteLine("Removed verified roster duplicates: " + removed);
    }
    public static void Run(string baseAssets, string expRoot, string targetAssets) {
        try { CleanRosterCopies(expRoot, targetAssets); }
        catch (IOException e) { Console.Error.WriteLine(e.Message); }
        catch (UnauthorizedAccessException e) { Console.Error.WriteLine(e.Message); }
        string normTarget = Path.GetFullPath(targetAssets).TrimEnd('\\') + "\\";
        var byKey = new Dictionary<string, List<string>>(StringComparer.OrdinalIgnoreCase);
        var roots = new List<string>();
        if (Directory.Exists(baseAssets)) roots.Add(baseAssets);
        if (Directory.Exists(expRoot)) {
            foreach (var d in Directory.GetDirectories(expRoot)) {
                string name = Path.GetFileName(d);
                if (name.StartsWith(".")) continue;
                string sa = Path.Combine(d, "scene-assets");
                if (Directory.Exists(sa) && !Path.GetFullPath(sa).TrimEnd('\\').Equals(normTarget.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase))
                    roots.Add(sa);
            }
        }
        foreach (var root in roots) {
            foreach (var f in Directory.EnumerateFiles(root, "*", SearchOption.AllDirectories)) {
                if (!Allowed.Contains(Path.GetExtension(f))) continue;
                long len = new FileInfo(f).Length;
                if (len < 4096) continue;
                string key = Path.GetFileName(f) + "|" + len.ToString();
                List<string> list;
                if (!byKey.TryGetValue(key, out list)) { list = new List<string>(); byKey[key] = list; }
                list.Add(f);
            }
        }
        var shaCache = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        int linked = 0; long saved = 0;
        foreach (var dst in Directory.EnumerateFiles(targetAssets, "*", SearchOption.AllDirectories)) {
            if (!Allowed.Contains(Path.GetExtension(dst))) continue;
            long len = new FileInfo(dst).Length;
            string key = Path.GetFileName(dst) + "|" + len.ToString();
            List<string> candidates;
            if (len < 4096 || !byKey.TryGetValue(key, out candidates)) continue;
            ulong dstId = FileId(dst);
            string dstSha = null;
            foreach (var src in candidates) {
                ulong srcId = FileId(src);
                if (srcId != 0 && srcId == dstId) break;
                if (dstSha == null) dstSha = Sha256(dst);
                string srcSha;
                if (!shaCache.TryGetValue(src, out srcSha)) { srcSha = Sha256(src); shaCache[src] = srcSha; }
                if (srcSha != dstSha) continue;
                string tmp = dst + ".hl_tmp", bak = dst + ".hl_bak";
                try {
                    if (File.Exists(tmp)) File.Delete(tmp);
                    if (File.Exists(bak)) File.Delete(bak);
                    if (CreateHardLinkW(tmp, src, IntPtr.Zero)) {
                        File.Move(dst, bak);
                        File.Move(tmp, dst);
                        File.Delete(bak);
                        linked++; saved += len;
                    }
                } catch {
                    try { if (!File.Exists(dst) && File.Exists(bak)) File.Move(bak, dst); } catch {}
                    try { if (File.Exists(tmp)) File.Delete(tmp); } catch {}
                }
                break;
            }
        }
        if (linked > 0) Console.WriteLine(string.Format("Hardlink dedupe: {0} files, saved {1:N2} GB", linked, saved / 1073741824.0));
    }
}
"@
}

try {
    [TowerAssetDedupe]::Run($BaseAssets, $ExpRoot, $TargetAssets)
} catch {}
