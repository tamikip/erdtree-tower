using SoulsFormats;
using System.Globalization;
using System.Text.RegularExpressions;

/// 提升召唤骨灰的血量/攻击成长曲线与基础全属性减伤（幂等补丁，直接按强化等级计算目标值）：
/// 1. 填平原版 +0..+6 的低血与攻击平台期（原版 +3→+5 两级只涨 18% 血 / 13% 攻），改为平滑递增至 +10（血 9.0×、攻 4.0×）。
/// 2. 提高 +11..+39 的血量与攻击外推成长斜率（带温和复利），适配第三幕后期与无尽模式。
/// 3. 为所有骨灰成长特效附加全属性减伤（+0 28% → +10 35% → +39 45%），弥补骨灰不会翻滚的短板。
/// 4. 仿身泪滴（290200 系列）仅改血量与减伤，五项攻击倍率保持原版 1.0× 不动。
static class SpiritDurabilityAssets {
    static readonly string[] CutFields = [
        "neutralDamageCutRate", "slashDamageCutRate", "blowDamageCutRate", "thrustDamageCutRate",
        "magicDamageCutRate", "fireDamageCutRate", "thunderDamageCutRate", "darkDamageCutRate"
    ];
    static readonly string[] AttackFields = [
        "physicsAttackPowerRate", "magicAttackPowerRate", "fireAttackPowerRate", "thunderAttackPowerRate", "darkAttackPowerRate"
    ];
    // 290000 系列 +0..+10 目标血量倍率（相对原版 1.00 / 1.28 / 1.81 / 2.27 / 2.41 / 2.69 / 3.25 / 4.13 / 5.59 / 7.05 / 7.42）
    static readonly float[] HpCurve = [1.50f, 2.10f, 2.75f, 3.45f, 4.20f, 5.00f, 5.80f, 6.60f, 7.40f, 8.20f, 9.00f];
    // 290000 系列 +0..+10 目标攻击倍率（相对原版 1.00 / 1.20 / 1.49 / 1.76 / 1.83 / 2.00 / 2.28 / 2.67 / 3.32 / 3.75 / 3.80）
    static readonly float[] AtkCurve = [1.00f, 1.28f, 1.56f, 1.85f, 2.15f, 2.45f, 2.75f, 3.05f, 3.35f, 3.68f, 4.00f];

    // 三个原版成长系列（290000 / 290100 / 290200）相对 290000 的比例（保持各骨灰相对定位不变）
    static float HpFamilyScale(int family) => family switch {
        290100 => 0.89f,
        290200 => 0.50f,
        _ => 1.00f,
    };

    static float AtkFamilyScale(int family) => family switch {
        290100 => 0.84f,
        _ => 1.00f,
    };

    static float TargetHpRate(int family, int level) {
        float scale = HpFamilyScale(family);
        float baseHp = level <= 10
            ? HpCurve[level]
            : HpCurve[10] + 0.80f * (level - 10) * MathF.Pow(1.038f, level - 10);
        return MathF.Max(1.25f, MathF.Round(baseHp * scale * 1000f) / 1000f);
    }

    static float? TargetAtkRate(int family, int level) {
        if (family == 290200) return null; // 仿身泪滴直接复制玩家装备，攻击倍率保持 1.0×
        float scale = AtkFamilyScale(family);
        float baseAtk = level <= 10
            ? AtkCurve[level]
            : AtkCurve[10] + 0.28f * (level - 10) * MathF.Pow(1.028f, level - 10);
        return MathF.Max(1.00f, MathF.Round(baseAtk * scale * 1000f) / 1000f);
    }

    static float TargetCutRate(int level) {
        float cut = level <= 10
            ? 0.72f - 0.007f * level            // +0: 0.72 (-28%) -> +10: 0.65 (-35%)
            : 0.65f - 0.10f * ((level - 10) / 29f); // +10: 0.65 (-35%) -> +39: 0.55 (-45%)
        return MathF.Round(Math.Clamp(cut, 0.50f, 0.75f) * 1000f) / 1000f;
    }

    static void ApplyRow(PARAM.Row row, int family, int level) {
        row["maxHpRate"].Value = TargetHpRate(family, level);
        float cut = TargetCutRate(level);
        foreach (var f in CutFields) row[f].Value = cut;
        if (TargetAtkRate(family, level) is float atk) {
            foreach (var f in AttackFields) row[f].Value = atk;
        }
    }

    public static void Patch(string input, string output) {
        if (Path.GetFullPath(input) == Path.GetFullPath(output))
            throw new Exception("Separate staging output required");
        var reg = SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input, "regulation.bin"));
        var originals = reg.Files.ToDictionary(f => f.Name, f => f.Bytes.ToArray());
        var spFile = reg.Files.Single(f => Path.GetFileNameWithoutExtension(f.Name.Replace('\\', '/')) == "SpEffectParam");
        var defs = Environment.GetEnvironmentVariable("TOWER_PARAMDEFS") ?? "work/SoulsRandomizers/diste/Defs";
        var def = PARAMDEF.XmlDeserialize(Path.Combine(defs, "SpEffect.xml"));
        var effects = PARAM.Read(spFile.Bytes);
        effects.ApplyParamdef(def);

        var touched = new HashSet<int>();
        var rx = new Regex(@"^Tower spirit scaling (\d+)\+(\d+)$");

        // 1. 原版三组 +0..+10（290000..290010, 290100..290110, 290200..290210）
        foreach (int fam in new[] { 290000, 290100, 290200 }) {
            for (int lv = 0; lv <= 10; lv++) {
                int id = fam + lv;
                var row = effects.Rows.FirstOrDefault(r => r.ID == id);
                if (row == null) continue;
                ApplyRow(row, fam, lv);
                touched.Add(id);
            }
        }

        // 2. 爬塔 +11..+39 成长行（510000000..519999999）
        foreach (var row in effects.Rows) {
            if (row.ID < 510000000 || row.ID >= 520000000 || string.IsNullOrEmpty(row.Name)) continue;
            var m = rx.Match(row.Name);
            if (!m.Success) continue;
            int srcLast = int.Parse(m.Groups[1].Value, CultureInfo.InvariantCulture);
            int level = int.Parse(m.Groups[2].Value, CultureInfo.InvariantCulture);
            int fam = srcLast - srcLast % 100;
            ApplyRow(row, fam, level);
            touched.Add(row.ID);
        }

        // 校验：只修改 touched 行的 maxHpRate、8 项减伤率与 5 项攻击倍率，其余所有行和字段逐字节不变
        var before = PARAM.Read(originals[spFile.Name]);
        before.ApplyParamdef(def);
        var after = effects.Rows.ToDictionary(r => r.ID);
        var allowedFields = new HashSet<string>(CutFields.Concat(AttackFields)) { "maxHpRate" };
        foreach (var row in before.Rows) {
            foreach (var cell in row.Cells) {
                if (touched.Contains(row.ID) && allowedFields.Contains(cell.Def.InternalName)) continue;
                if (!System.Collections.StructuralComparisons.StructuralEqualityComparer.Equals(cell.Value, after[row.ID][cell.Def.InternalName].Value))
                    throw new Exception($"Unexpected SpEffect change: {row.ID}/{cell.Def.InternalName}");
            }
        }

        spFile.Bytes = effects.Write();
        Directory.CreateDirectory(output);
        var dest = Path.Combine(output, "regulation.bin");
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(dest, reg);
        if (new FileInfo(dest).Length >= 4799 * 1024) throw new Exception("Regulation size limit exceeded");
        var check = SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(dest);
        foreach (var f in check.Files) {
            if (!f.Bytes.SequenceEqual(f.Name == spFile.Name ? spFile.Bytes : originals[f.Name]))
                throw new Exception("Regulation roundtrip mismatch");
        }
        Console.WriteLine($"Spirit durability & attack patched: {touched.Count} scaling rows updated (HP/Atk +0..+39 smoothed, 28%-45% all damage negation, Mimic atk untouched); all other rows and tables preserved");
    }
}
