using SoulsFormats;
using System.Threading;
using System.Threading.Tasks;

internal static class DeltaRestore {
 public static void RunBatch(string jobsFile) {
  var jobs = new List<(string Kind, string BasePath, string DeltaPath, string OutPath)>();
  foreach (var raw in File.ReadAllLines(jobsFile)) {
   var line = raw.Trim();
   if (string.IsNullOrEmpty(line)) continue;
   var parts = line.Split('|');
   if (parts.Length != 4) continue;
   jobs.Add((parts[0], parts[1], parts[2], parts[3]));
  }
  if (jobs.Count == 0) return;

  var opts = new ParallelOptions { MaxDegreeOfParallelism = Math.Min(3, Environment.ProcessorCount) };
  int done = 0;
  int total = jobs.Count;

  Parallel.ForEach(jobs, opts, job => {
   var (kind, basePath, deltaPath, outPath) = job;
   var name = Path.GetFileName(outPath);
   var tmp = outPath + ".delta-tmp";
   try {
    var outDir = Path.GetDirectoryName(outPath);
    if (!string.IsNullOrEmpty(outDir)) Directory.CreateDirectory(outDir);

    if (kind == "tpf") {
     var delta = TPF.Read(deltaPath);
     if (delta.Textures.Count == 0) {
      File.Copy(basePath, outPath, true);
      Console.WriteLine($"TPF restored: {name} (copied)");
      return;
     }
     var tpf = TPF.Read(basePath);
     var byName = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
     for (int i = 0; i < tpf.Textures.Count; i++) {
      byName[tpf.Textures[i].Name] = i;
     }
     foreach (var tex in delta.Textures) {
      if (byName.TryGetValue(tex.Name, out int idx)) {
       tpf.Textures[idx] = tex;
      } else {
       byName[tex.Name] = tpf.Textures.Count;
       tpf.Textures.Add(tex);
      }
     }
     tpf.Compression = new DCX.DcxKrakCompressionInfo(1);
     tpf.Write(tmp);
     File.Move(tmp, outPath, true);
     Console.WriteLine($"TPF restored: {name} ({tpf.Textures.Count} textures)");
    } else if (kind == "bnd") {
     var delta = BND4.Read(deltaPath);
     if (delta.Files.Count == 0) {
      File.Copy(basePath, outPath, true);
      Console.WriteLine($"BND4 restored: {name} (copied)");
      return;
     }
     var bnd = BND4.Read(basePath);
     var byId = new Dictionary<int, int>();
     for (int i = 0; i < bnd.Files.Count; i++) {
      byId[bnd.Files[i].ID] = i;
     }
     foreach (var f in delta.Files) {
      if (byId.TryGetValue(f.ID, out int idx)) {
       bnd.Files[idx] = f;
      } else {
       byId[f.ID] = bnd.Files.Count;
       bnd.Files.Add(f);
      }
     }
     bnd.Files.Sort((a, b) => a.ID.CompareTo(b.ID));
     long payloadBytes = bnd.Files.Sum(f => (long)f.Bytes.Length);
     if (payloadBytes < 512L * 1024 * 1024) {
      bnd.Compression = new DCX.DcxKrakCompressionInfo(1);
      bnd.Write(tmp);
     } else {
      Assets.WriteFastDcxDflt(bnd, tmp);
     }
     File.Move(tmp, outPath, true);
     Console.WriteLine($"BND4 restored: {name} ({bnd.Files.Count} files)");
    } else {
     throw new InvalidOperationException($"Unknown delta kind: {kind}");
    }
   } catch (Exception ex) {
    try { if (File.Exists(tmp)) File.Delete(tmp); } catch { }
    throw new InvalidOperationException($"{kind}/{name}: {ex.Message}", ex);
   } finally {
    var cur = Interlocked.Increment(ref done);
    Console.WriteLine($"PACK_PROGRESS {cur}/{total} {name}");
   }
  });
 }
}
