using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Threading;

namespace Tower.Launcher
{
    /// <summary>
    /// 拓展包静态只读资源 NTFS 硬链接去重：
    /// 首次启动检测到已安装拓展包且无 <c>expansions\.dedupe-v1.stamp</c> 时后台静默执行一次，
    /// 把拓展包之间以及与基础包完全一致的只读资源替换为硬链接，释放重复磁盘占用；
    /// 后续通过启动器下载/安装新拓展包后也可对单个包增量去重。
    /// </summary>
    internal static class ExpansionDedupe
    {
        internal const string StampFileName = ".dedupe-v1.stamp";
        private const long MinFileBytes = 4096;

        private static readonly HashSet<string> AllowedExtensions = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            ".dcx", ".tpfbdt", ".tpfbhd", ".rgba", ".dds", ".png",
            ".mp3", ".wem", ".bnk", ".hks", ".hkx", ".gfx", ".tpf", ".flver"
        };

        private static int runningFlag;

        internal readonly struct Result
        {
            public readonly int LinkedFiles;
            public readonly long SavedBytes;
            public readonly bool Completed;

            public Result(int linkedFiles, long savedBytes, bool completed)
            {
                LinkedFiles = linkedFiles;
                SavedBytes = savedBytes;
                Completed = completed;
            }
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct ByHandleFileInformation
        {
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
        private static extern IntPtr CreateFileW(string path, uint access, uint share, IntPtr security, uint disposition, uint flags, IntPtr template);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool GetFileInformationByHandle(IntPtr handle, out ByHandleFileInformation info);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CloseHandle(IntPtr handle);

        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        private static extern bool CreateHardLinkW(string newLinkPath, string existingPath, IntPtr security);

        private static readonly IntPtr InvalidHandleValue = new IntPtr(-1);

        internal static bool Busy => Volatile.Read(ref runningFlag) != 0;

        [StructLayout(LayoutKind.Sequential)]
        struct StandardInfo
        {
            public long AllocationSize, EndOfFile;
            public uint Links;
            public byte DeletePending, Directory;
        }

        [DllImport("kernel32.dll", SetLastError = true)]
        static extern bool GetFileInformationByHandleEx(IntPtr handle, int type, out StandardInfo info, int size);

        internal static (uint Volume, ulong Id, uint Links, long Bytes) Storage(string path)
        {
            var handle = CreateFileW(path, 0, 7, IntPtr.Zero, 3, 0x00200000, IntPtr.Zero);
            if (handle == InvalidHandleValue) return default;
            try
            {
                if (!GetFileInformationByHandle(handle, out var info) || (info.FileAttributes & 0x400) != 0 ||
                    !GetFileInformationByHandleEx(handle, 1, out var data, Marshal.SizeOf<StandardInfo>())) return default;
                return (info.VolumeSerialNumber, ((ulong)info.FileIndexHigh << 32) | info.FileIndexLow, data.Links, data.AllocationSize);
            }
            finally { CloseHandle(handle); }
        }

        private static ulong GetFileId(string path)
        {
            var handle = CreateFileW(path, 0, 7 /* Read|Write|Delete */, IntPtr.Zero, 3 /* OPEN_EXISTING */, 0x02000000 /* BACKUP_SEMANTICS */, IntPtr.Zero);
            if (handle == InvalidHandleValue) return 0;
            try
            {
                return GetFileInformationByHandle(handle, out var info)
                    ? (((ulong)info.FileIndexHigh << 32) | info.FileIndexLow)
                    : 0;
            }
            finally
            {
                CloseHandle(handle);
            }
        }

        private static string ComputeSha256(string path)
        {
            using var sha = SHA256.Create();
            using var fs = File.OpenRead(path);
            return BitConverter.ToString(sha.ComputeHash(fs)).Replace("-", "");
        }

        private static bool IsEligibleFile(string fullPath, string assetsRoot)
        {
            var ext = Path.GetExtension(fullPath);
            if (string.IsNullOrEmpty(ext) || !AllowedExtensions.Contains(ext)) return false;
            // 绝不触碰 msg/ 文本目录
            if (fullPath.Length > assetsRoot.Length + 4)
            {
                var rel = fullPath.Substring(assetsRoot.Length).TrimStart('\\', '/');
                if (rel.StartsWith("msg\\", StringComparison.OrdinalIgnoreCase)
                    || rel.StartsWith("msg/", StringComparison.OrdinalIgnoreCase))
                    return false;
            }
            return true;
        }

        private static string[] ListExpansionDirs(string expRoot)
        {
            if (!Directory.Exists(expRoot)) return Array.Empty<string>();
            var dirs = new List<string>();
            try
            {
                foreach (var dir in Directory.GetDirectories(expRoot))
                {
                    var name = Path.GetFileName(dir);
                    if (string.IsNullOrEmpty(name) || name.StartsWith(".", StringComparison.Ordinal)) continue;
                    if (Directory.Exists(Path.Combine(dir, "scene-assets"))) dirs.Add(dir);
                }
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }

            // 单包优先作为规范源，组合包排在后面以便优先链接到基础包与单包
            return dirs
                .OrderBy(d =>
                {
                    var n = Path.GetFileName(d);
                    var idx = Array.IndexOf(Expansion.KnownSingles, n);
                    return idx >= 0 ? idx : 100;
                })
                .ThenBy(d => Path.GetFileName(d), StringComparer.OrdinalIgnoreCase)
                .ToArray();
        }

        /// <summary>启动器首次静默去重：已有标记或无已装拓展包时直接跳过。</summary>
        internal static Result RunStartupIfNeeded(string installDir, Func<bool> shouldAbort, Action<string>? log = null)
        {
            var expRoot = Path.Combine(installDir, "expansions");
            var stampPath = Path.Combine(expRoot, StampFileName);
            if (File.Exists(stampPath)) return new Result(0, 0, false);

            var expDirs = ListExpansionDirs(expRoot);
            if (expDirs.Length == 0) return new Result(0, 0, false);

            if (Interlocked.CompareExchange(ref runningFlag, 1, 0) != 0)
                return new Result(0, 0, false);

            try
            {
                var result = DedupeTargets(installDir, expDirs, shouldAbort, log, out var unsupportedFs);
                if (result.Completed)
                {
                    try
                    {
                        var note = unsupportedFs
                            ? $"skipped=non-ntfs utc={DateTime.UtcNow:O}\n"
                            : $"linked={result.LinkedFiles} saved_bytes={result.SavedBytes} utc={DateTime.UtcNow:O}\n";
                        File.WriteAllText(stampPath, note, new UTF8Encoding(false));
                    }
                    catch (IOException) { }
                    catch (UnauthorizedAccessException) { }
                }
                return result;
            }
            finally
            {
                Interlocked.Exchange(ref runningFlag, 0);
            }
        }

        /// <summary>对单个新安装的拓展包执行增量硬链接去重。</summary>
        internal static Result DedupeSinglePack(string installDir, string packId, Func<bool> shouldAbort, Action<string>? log = null)
        {
            var targetDir = Path.Combine(installDir, "expansions", packId);
            if (!Directory.Exists(Path.Combine(targetDir, "scene-assets")))
                return new Result(0, 0, false);

            if (Interlocked.CompareExchange(ref runningFlag, 1, 0) != 0)
                return new Result(0, 0, false);

            try
            {
                return DedupeTargets(installDir, new[] { targetDir }, shouldAbort, log, out _);
            }
            finally
            {
                Interlocked.Exchange(ref runningFlag, 0);
            }
        }

        private static Result DedupeTargets(string installDir, string[] targetExpDirs, Func<bool> shouldAbort, Action<string>? log, out bool unsupportedFs)
        {
            unsupportedFs = false;
            var baseAssets = Path.Combine(installDir, "scene-assets");
            var expRoot = Path.Combine(installDir, "expansions");
            var targetSet = new HashSet<string>(
                targetExpDirs.Select(d => Path.GetFullPath(d).TrimEnd('\\')),
                StringComparer.OrdinalIgnoreCase);

            var byKey = new Dictionary<string, List<string>>(StringComparer.OrdinalIgnoreCase);
            var shaCache = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

            void IndexDirectory(string assetsDir)
            {
                if (!Directory.Exists(assetsDir)) return;
                IEnumerable<string> files;
                try { files = Directory.EnumerateFiles(assetsDir, "*", SearchOption.AllDirectories); }
                catch (IOException) { return; }
                catch (UnauthorizedAccessException) { return; }

                foreach (var file in files)
                {
                    if (!IsEligibleFile(file, assetsDir)) continue;
                    long len;
                    try { len = new FileInfo(file).Length; }
                    catch (IOException) { continue; }
                    catch (UnauthorizedAccessException) { continue; }
                    if (len < MinFileBytes) continue;

                    var key = Path.GetFileName(file) + "|" + len.ToString();
                    if (!byKey.TryGetValue(key, out var list))
                    {
                        list = new List<string>(2);
                        byKey[key] = list;
                    }
                    list.Add(file);
                }
            }

            if (shouldAbort()) return new Result(0, 0, false);
            IndexDirectory(baseAssets);

            // 单包增量去重时，把其他已装拓展包也纳入只读候选源
            foreach (var dir in ListExpansionDirs(expRoot))
            {
                var full = Path.GetFullPath(dir).TrimEnd('\\');
                if (!targetSet.Contains(full))
                    IndexDirectory(Path.Combine(dir, "scene-assets"));
            }

            int linked = 0;
            long saved = 0;
            int scanned = 0;

            foreach (var expDir in targetExpDirs)
            {
                if (shouldAbort()) return new Result(linked, saved, false);
                var assetsDir = Path.Combine(expDir, "scene-assets");
                if (!Directory.Exists(assetsDir)) continue;

                IEnumerable<string> files;
                try { files = Directory.EnumerateFiles(assetsDir, "*", SearchOption.AllDirectories); }
                catch (IOException) { continue; }
                catch (UnauthorizedAccessException) { continue; }

                foreach (var dst in files)
                {
                    if ((++scanned & 63) == 0 && shouldAbort())
                        return new Result(linked, saved, false);

                    if (!IsEligibleFile(dst, assetsDir)) continue;
                    long len;
                    try { len = new FileInfo(dst).Length; }
                    catch (IOException) { continue; }
                    catch (UnauthorizedAccessException) { continue; }
                    if (len < MinFileBytes) continue;

                    var key = Path.GetFileName(dst) + "|" + len.ToString();
                    if (!byKey.TryGetValue(key, out var candidates))
                    {
                        byKey[key] = new List<string>(2) { dst };
                        continue;
                    }

                    ulong dstId = GetFileId(dst);
                    string? dstSha = null;
                    bool matched = false;

                    foreach (var src in candidates)
                    {
                        ulong srcId = GetFileId(src);
                        if (srcId != 0 && srcId == dstId)
                        {
                            matched = true;
                            break;
                        }
                        try
                        {
                            dstSha ??= ComputeSha256(dst);
                            if (!shaCache.TryGetValue(src, out var srcSha))
                            {
                                srcSha = ComputeSha256(src);
                                shaCache[src] = srcSha;
                            }
                            if (!string.Equals(srcSha, dstSha, StringComparison.Ordinal)) continue;
                        }
                        catch (IOException) { continue; }
                        catch (UnauthorizedAccessException) { continue; }

                        var tmp = dst + ".hl_tmp";
                        var bak = dst + ".hl_bak";
                        try
                        {
                            if (File.Exists(tmp)) File.Delete(tmp);
                            if (File.Exists(bak)) File.Delete(bak);
                            if (CreateHardLinkW(tmp, src, IntPtr.Zero))
                            {
                                File.Move(dst, bak);
                                File.Move(tmp, dst);
                                File.Delete(bak);
                                linked++;
                                saved += len;
                                matched = true;
                            }
                            else
                            {
                                int err = Marshal.GetLastWin32Error();
                                // ERROR_INVALID_FUNCTION (1, 非 NTFS 分区) 或 ERROR_NOT_SAME_DEVICE (17, 跨卷)
                                if (err == 1 || err == 17)
                                {
                                    unsupportedFs = true;
                                    log?.Invoke($"拓展包空间优化跳过：当前磁盘不支持同卷 NTFS 硬链接（Win32={err}）");
                                    return new Result(linked, saved, true);
                                }
                            }
                        }
                        catch (Exception)
                        {
                            try { if (!File.Exists(dst) && File.Exists(bak)) File.Move(bak, dst); } catch { }
                            try { if (File.Exists(tmp)) File.Delete(tmp); } catch { }
                        }
                        break;
                    }

                    if (!matched) candidates.Add(dst);
                }
            }

            if (linked > 0)
                log?.Invoke($"拓展包空间去重完成：硬链接 {linked} 个文件，释放 {saved / 1073741824.0:0.00} GB");
            return new Result(linked, saved, true);
        }
    }
}
