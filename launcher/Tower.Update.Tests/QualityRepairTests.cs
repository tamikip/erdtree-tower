using Tower.Launcher;
using Xunit;

namespace Tower.Update.Tests;

public class QualityRepairTests : IDisposable
{
    private readonly string _tempDir;

    public QualityRepairTests()
    {
        _tempDir = Path.Combine(Path.GetTempPath(), "tower-qual-repair-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(Path.Combine(_tempDir, "scene-assets"));
    }

    public void Dispose()
    {
        try { if (Directory.Exists(_tempDir)) Directory.Delete(_tempDir, true); } catch { }
    }

    private void WriteCatalog(int variantCount)
    {
        var lines = new List<string>();
        // Vanilla entries (< 200M) should never count toward repair trigger
        for (int i = 0; i < 1000; i++)
            lines.Add($"weapon|{1000000 + i}|1000000|0|普通·短剑|0");
        // Extension variant entries (>= 200M)
        for (int i = 0; i < variantCount; i++)
            lines.Add($"weapon|{200000000 + i * 10000}|160000000|{i % 4}|普通·法魂剑|0");
        File.WriteAllLines(Path.Combine(_tempDir, "scene-assets", "affix-v2-catalog.txt"), lines);
    }

    [Fact]
    public void MissingCatalog_ReturnsFalse()
    {
        Assert.False(Expansion.NeedsQualityRowRepair(_tempDir));
    }

    [Fact]
    public void HealthyProfiles1Catalog_492Variants_ReturnsFalse()
    {
        WriteCatalog(492);
        Assert.False(Expansion.NeedsQualityRowRepair(_tempDir));
    }

    [Fact]
    public void OversizedProfiles2Catalog_984Variants_ReturnsTrue()
    {
        WriteCatalog(984);
        Assert.True(Expansion.NeedsQualityRowRepair(_tempDir));
    }
}
