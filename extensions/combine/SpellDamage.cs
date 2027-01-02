using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Collections;

// Convergence replaces some vanilla rows in place. Fork just the imported paths,
// leaving the original spells, their quality variants and existing remaps intact.
static class SpellDamage
{
    const int First = 157001000;

    sealed class Table
    {
        readonly PARAM data;
        readonly Dictionary<int, PARAM.Row> rows;
        readonly BinderFile file;
        readonly bool repair;
        public bool Changed { get; private set; }

        public Table(BinderFile file, string def, bool repair)
        {
            this.file = file;
            this.repair = repair;
            data = PARAM.Read(file.Bytes);
            data.ApplyParamdef(PARAMDEF.XmlDeserialize(def));
            rows = data.Rows.ToDictionary(r => r.ID);
        }

        InvalidDataException Conflict(int id, string field) =>
            new($"Unexpected spell data: {Path.GetFileName(file.Name)} {id} {field}");

        PARAM.Row Get(int id) => rows.TryGetValue(id, out var r) ? r : throw Conflict(id, "missing");

        public int Value(int id, string field) => Convert.ToInt32(Get(id)[field].Value);

        public void Check(int id, params (string field, int value)[] expected)
        {
            foreach (var (field, value) in expected)
                if (Value(id, field) != value) throw Conflict(id, field);
        }

        public void Route(int id, string field, int from, int to)
        {
            int current = Value(id, field);
            if (current == to) return;
            if (!repair || current != from) throw Conflict(id, field);
            Get(id)[field].Value = to;
            Changed = true;
        }

        public void Fork(int id, int donor, params (string field, double value)[] edits)
        {
            var row = new PARAM.Row(Get(donor)) { ID = id };
            foreach (var (field, value) in edits)
                row[field].Value = Convert.ChangeType(value, row[field].Value.GetType());
            if (rows.TryGetValue(id, out var existing))
            {
                foreach (var (a, b) in row.Cells.Zip(existing.Cells))
                    if (!StructuralComparisons.StructuralEqualityComparer.Equals(a.Value, b.Value))
                        throw Conflict(id, "occupied");
                return;
            }
            if (!repair) throw Conflict(id, "missing");
            rows.Add(id, row);
            data.Rows.Add(row);
            Changed = true;
        }

        public BinderFile Write()
        {
            if (rows.Count > ushort.MaxValue) throw new InvalidDataException($"Too many rows in {file.Name}");
            data.Rows.Sort((x, y) => x.ID.CompareTo(y.ID));
            file.Bytes = data.Write();
            return file;
        }
    }

    public static void Apply(string root, string defs, bool repair)
    {
        var path = Path.Combine(root, "regulation.bin");
        var reg = RegulationDecryptor.DecryptERRegulation(path);
        Table Open(string name, string def) =>
            new(reg.Files.Single(f => Path.GetFileName(f.Name) == name + ".param"),
                Path.Combine(defs, def + ".xml"), repair);
        var m = Open("Magic", "MagicParam");
        var b = Open("Bullet", "BulletParam");
        var a = Open("AtkParam_Pc", "AtkParam");

        m.Check(6850, ("refType", 31), ("refId1", 10686000));
        m.Check(6860, ("refType", 43), ("refCategory1", 1));
        a.Check(68601, ("atkPhys", 230), ("opposeTarget", 1));
        b.Check(10687111, ("numShoot", 9), ("intervalCreateBulletId", 10687112));
        b.Check(10623151, ("HitBulletID", 10623152), ("atkId_Bullet", 62315));
        b.Check(10686002, ("sfxId_Bullet", 647260));
        a.Fork(First, 68601, ("atkPhys", 200), ("atkStam", 180), ("subCategory1", 0));
        b.Fork(First, 10687111, ("atkId_Bullet", First), ("intervalCreateBulletId", First + 1),
            ("shootAngleInterval", 10), ("shootAngleYMaxRandom", 0), ("spEffectIDForShooter", 1685107),
            ("spEffectId0", 550100), ("spEffectId1", 8000095));
        b.Fork(First + 1, 10623151, ("HitBulletID", First + 2), ("atkId_Bullet", First), ("spEffectId0", 550100));
        b.Fork(First + 2, 10686002, ("atkId_Bullet", First));
        m.Route(6860, "refId1", 10686000, First);

        int touch = File.ReadLines(Path.Combine(root, "convergence-spell-remaps.tsv"))
            .Where(s => s.StartsWith("Bullet\t10730100\t", StringComparison.Ordinal))
            .Select(s => int.Parse(s.Split('\t')[2])).Single();
        if (touch == 10730100) throw new InvalidDataException("Expected private Convergence bullet 10730100");
        m.Check(7301, ("refType", 23), ("refCategory1", 1), ("refId1", touch));
        b.Check(touch, ("sfxId_Bullet", 527015), ("HitBulletID", 10730101));
        a.Check(73011, ("atkFire", 40), ("opposeTarget", 1));
        a.Fork(First + 1, 73011, ("mapHitType", 1));
        b.Route(touch, "atkId_Bullet", 73010, First + 1);

        // Keep separate attack rows so a spell affix cannot buff its sibling.
        foreach (var (bullet, sfx, id) in new[] { (10449102, 630540, First + 2), (10449400, 1523877, First + 3) })
        {
            b.Check(bullet, ("sfxId_Bullet", sfx));
            a.Fork(id, 44205, ("atkMag", 18), ("finalDamageRateId", 0), ("overwriteAttackElementCorrectId", 16000));
            b.Route(bullet, "atkId_Bullet", 44205, id);
        }
        m.Check(4780, ("replaceMagicId", 4781));
        m.Check(4781, ("refId3", 10478100));
        b.Check(10478100, ("sfxId_Bullet", 646217));
        a.Fork(First + 4, 41001, ("atkMag", 0), ("atkObj", 100), ("atkPhys", 225), ("atkStam", 75),
            ("atkSuperArmor", 20), ("finalDamageRateId", 0), ("overwriteAttackElementCorrectId", 16000),
            ("spAttribute", 10), ("spAttributeVariationValue", 4));
        b.Route(10478100, "atkId_Bullet", 41001, First + 4);

        m.Check(5012, ("refId4", 10501211), ("refId6", 10501215));
        b.Check(10501211, ("sfxId_Bullet", 523382));
        a.Fork(First + 5, 50100, ("atkDark", 282), ("atkMag", 0), ("atkStam", 230),
            ("atkSuperArmor", 10), ("finalDamageRateId", 0), ("overwriteAttackElementCorrectId", 16000));
        a.Fork(First + 6, 50101, ("atkDark", 50), ("atkMag", 0),
            ("finalDamageRateId", 0), ("overwriteAttackElementCorrectId", 16000));
        b.Route(10501211, "atkId_Bullet", 50100, First + 5);
        b.Route(10501215, "HitBulletID", 10501001, First + 11);
        for (int i = 1; i <= 10; i++)
        {
            int id = First + 10 + i, donor = 10501000 + i;
            b.Check(donor, ("HitBulletID", donor + 1));
            if (i % 2 == 1)
                b.Fork(id, donor, ("dmgHitRecordLifeTime", 1), ("HitBulletID", id + 1));
            else
                b.Fork(id, donor, ("dmgHitRecordLifeTime", 1), ("HitBulletID", i == 10 ? -1 : id + 1),
                    ("spEffectId1", 8000090), ("atkId_Bullet", First + 6), ("intervalCreateBulletId", First + 21));
        }
        b.Fork(First + 21, 10501020, ("dmgHitRecordLifeTime", 1), ("spEffectId1", 8000090),
            ("hitRadius", 1.3), ("atkId_Bullet", First + 6));

        // The combo relocates the burning effect. Use the same one as the parent.
        string moves = Path.Combine(root, "..", "remaps.tsv");
        int burn = File.Exists(moves) ? File.ReadLines(moves)
            .Where(s => s.StartsWith("convergence\tSpEffectParam\t108500\t", StringComparison.Ordinal))
            .Select(s => int.Parse(s.Split('\t')[3])).SingleOrDefault(108500) : 108500;
        b.Check(10611105, ("sfxId_Bullet", 647324), ("spEffectId0", burn));
        b.Check(10611009, ("sfxId_Bullet", 524084));
        b.Route(10611105, "intervalCreateBulletId", 10611006, First + 30);
        b.Fork(First + 30, 10611006, ("HitBulletID", First + 31));
        b.Fork(First + 31, 10611007, ("intervalCreateBulletId", First + 32));
        b.Fork(First + 32, 10611008, ("HitBulletID", First + 33));
        b.Fork(First + 33, 10611009, ("spEffectId0", burn), ("spEffectId1", 8000095));
        foreach (int bullet in new[] { 10631310, 10631503 })
        {
            b.Check(bullet, ("sfxId_Bullet", 524132));
            b.Route(bullet, "HitBulletID", 10631001, First + 34);
        }
        b.Fork(First + 34, 10631001, ("HitBulletID", First + 35));
        b.Fork(First + 35, 10631002, ("spEffectId1", 8000095));

        var changed = new[] { m, b, a }.Where(t => t.Changed).Select(t => t.Write()).ToArray();
        if (changed.Length == 0) return;
        ProfileAssets.Replace(path, tmp =>
        {
            RegulationDecryptor.EncryptERRegulation(tmp, reg);
            var check = RegulationDecryptor.DecryptERRegulation(tmp);
            foreach (var f in changed)
                if (!f.Bytes.AsSpan().SequenceEqual(check.Files.Single(x => x.Name == f.Name).Bytes))
                    throw new IOException($"Spell readback failed for {f.Name}");
        });
    }
}
