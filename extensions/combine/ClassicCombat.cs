using System.Security.Cryptography;
using SoulsFormats;

static class ClassicCombat
{
    const string Input = "4774F926BC830CCB33D4D0B3E0BA1094552ABC3148321F1787D0E5880E21444F";
    const string Output = "DE2D69DFC70CF83F15F5EEFCDAC267A31146DEB0E4A8C99B05DB0BD9B1EF32AC";

    static string Hash(byte[] bytes) => Convert.ToHexString(SHA256.HashData(bytes));

    // Restoring compact profiles can change the compression while preserving the original binder.
    internal static bool MatchesAnimation(string path, int length, string content, params string[] packedHashes)
    {
        using var stream = File.OpenRead(path);
        if (packedHashes.Length > 0 && packedHashes.Contains(Convert.ToHexString(SHA256.HashData(stream)))) return true;
        stream.Position = 0;
        Span<byte> header = stackalloc byte[32];
        if (stream.Read(header) != header.Length || !header[..4].SequenceEqual("DCX\0"u8) ||
            !header[24..28].SequenceEqual("DCS\0"u8) ||
            System.Buffers.Binary.BinaryPrimitives.ReadInt32BigEndian(header[28..]) != length) return false;
        return Hash(DCX.Decompress(File.ReadAllBytes(path))) == content;
    }

    static bool IsClassic(string hash) => hash is Output or CombatGraph.MainBow or CombatGraph.MainRouted or CombatGraph.MainControls or CombatGraph.MainSplit;

    static string Controls(string script)
    {
        var hash = Hash(System.Text.Encoding.UTF8.GetBytes(script));
        if (IsClassic(hash)) return script;
        if (hash != Input)
            throw new InvalidDataException("Unexpected player script after weapon art routing");
        // Ranges are pinned to the exact routed script above. Keep catalyst and weapon-specific branches.
        var lines = script.Split('\n');
        void Drop(int first, int last) => Array.Clear(lines, first - 1, last - first + 1);
        lines[3028 - 1] += "\n" + """
    local hand = c_Style == HAND_LEFT_BOTH and HAND_LEFT or HAND_RIGHT
    local kind = env(GetEquipWeaponCategory, hand)
    local special = env(GetEquipWeaponSpecialCategoryNumber, hand)
    if not MOD_COMBO_CHAIN_INDEX_TABLE["R"..kind.."S"..special] then
        local r1, r2 = "W_AttackRightLight1", "W_AttackRightHeavy1Start"
        local l1, l2 = "W_AttackLeftLight1", "W_AttackLeftHeavy1"
        local b1, b2 = "W_AttackBothLight1", "W_AttackBothHeavy1Start"
        if fromStyle == "LIGHT1" or fromStyle == "LIGHT3" or fromStyle == "LIGHT5" then
            return "W_AttackRightHeavy1SubStart", l1, l2
        elseif fromStyle == "LIGHT2" or fromStyle == "LIGHT4" then
            return r2, l1, l2
        elseif fromStyle == "HEAVY1" then
            return l1, l2
        elseif fromStyle == "HEAVY2" then
            return r1, l1, l2
        elseif fromStyle == "LIGHT1_BOTH" or fromStyle == "LIGHT3_BOTH" or fromStyle == "LIGHT4_BOTH" or fromStyle == "LIGHT5_BOTH" then
            return "W_AttackBothHeavy1SubStart"
        elseif fromStyle == "LIGHT2_BOTH" or fromStyle == "BOTH_ROLL" or fromStyle == "BOTH_CROUCH" or fromStyle == "BOTH_BACKSTEP"
            or fromStyle == "BOTH_RUN" or fromStyle == "BOTH_RUN_HEAVY" or fromStyle == "BOTH_COUNTER" then
            return b2
        elseif fromStyle == "HEAVY1_BOTH" then
            if g_ComboReset == TRUE then return b1 end
            return "W_AttackBothLightSubStart"
        elseif fromStyle == "HEAVY2_BOTH" then
            return b1
        elseif fromStyle == "JUMP_LAND" or fromStyle == "JUMP_LAND_HEAVY" or fromStyle == "JUMP_LAND_POWER_STANCE" then
            if g_ComboReset ~= TRUE then
                r1, b1 = "W_AttackRightLightSubStart", "W_AttackBothLightSubStart"
            end
            return r1, r2, "W_AttackLeftLight2", l2, b1, b2
        elseif fromStyle == "LIGHT1_LEFT" or fromStyle == "LIGHT2_LEFT" or fromStyle == "LIGHT3_LEFT" or fromStyle == "LIGHT4_LEFT" or fromStyle == "LIGHT5_LEFT"
            or fromStyle == "POWER_STANCE1" or fromStyle == "POWER_STANCE2" or fromStyle == "POWER_STANCE3" or fromStyle == "POWER_STANCE4" or fromStyle == "POWER_STANCE5" then
            return r1, r2
        else
            return r2
        end
    end
""";
        lines[13518 - 1] = lines[13518 - 1].Replace(", l2,", ", \"W_AttackLeftLight1\",");
        Drop(4186, 4187); // Paired swords and guard
        Drop(4191, 4196);
        Drop(5475, 5476);
        Drop(5511, 5515); // No directional overrides for R1/R2
        Drop(5573, 5595);
        Drop(5639, 5652);
        Drop(5798, 5829);
        Drop(5523, 5526); // Shield poke
        lines[5528 - 1] = "            if is_spear == TRUE or is_rapier == TRUE or is_large_spear == TRUE or is_large_rapier == TRUE then";
        Drop(5529, 5534);
        lines[5535 - 1] = "                if env(ActionDuration, ACTION_ARM_L1) > 0 then";
        Drop(5551, 5557);
        Drop(5559, 5560);
        Drop(5713, 5720); // L1 dual attack
        Drop(5726, 5726);
        lines[5906 - 1] = "        if GetEquipType(atk_hand, WEAPON_CATEGORY_STAFF, WEAPON_CATEGORY_SMALL_ARROW, WEAPON_CATEGORY_ARROW,";
        Drop(6392, 6399);
        Drop(6401, 6401);
        Drop(28527, 28527); // Jump and landing
        Drop(28529, 28532);
        Drop(28535, 28535);
        Drop(28581, 28586);
        return string.Join('\n', lines.Where(line => line != null)).ReplaceLineEndings("\n");
    }

    internal static void Write(string path, BND4 binder)
    {
        var temp = path + "." + Guid.NewGuid().ToString("N");
        try
        {
            binder.Write(temp);
            var result = BND4.Read(temp).Files;
            if (result.Count != binder.Files.Count || result.Zip(binder.Files).Any(pair =>
                pair.First.ID != pair.Second.ID || pair.First.Name != pair.Second.Name ||
                !pair.First.Bytes.AsSpan().SequenceEqual(pair.Second.Bytes)))
                throw new InvalidDataException(path);
            File.Move(temp, path, true);
        }
        finally { File.Delete(temp); }
    }

    public static void Apply(string baseline, string target)
    {
        var script = Path.Combine(target, "action/script/c0000.hks");
        var text = File.ReadAllText(script).ReplaceLineEndings("\n");
        var patched = System.Text.Encoding.UTF8.GetBytes(Controls(text));
        if (!IsClassic(Hash(patched))) throw new InvalidDataException("Unexpected classic controls");
        const string events = "chr/c0000.anibnd.dcx", motions = "chr/c0000_a00_hi.anibnd.dcx";
        // Already converted release profiles can be staged without the game's Oodle library.
        if (IsClassic(Hash(File.ReadAllBytes(script))) &&
            (MatchesAnimation(Path.Combine(target, events), 153088362,
                "A7BB6C0D07730B8A8C77FBD64C00E48054F1A2F6E1266BE7519228C4DC9D7293",
                "3A4EA7873A48E344252C7EAA6E3AAB85C605AC996B4E25BAC405E671DC21F7F9") ||
            MatchesAnimation(Path.Combine(target, events), 150157738,
                "79D1A708A71BE4F8702DA84F98D404D30702F369414FD39CA20E0B9F2CBB7BC9",
                "4803B814B34CF6630BFEA6D904F9DA22514E16F46B08590F35CB975C06BE8526") ||
            MatchesAnimation(Path.Combine(target, events), 149285530,
                "D4E0810A97CE8385523336A725CD79F3592BDD1405E560A20A1E751F794C2AC7",
                "405AA9666140BCB7F162073596B0071D0A0C90DAFCB58138EED2F329EA573173",
                "C3EE79F329F799C296F73EA92EAE39D59E25E09EE043A1D4375D810BD49F1577",
                "64B63FE0FB89A20B011635B53F8CBC4187FCA9316086E2DDD4871868CB41BA11",
                "6FD85CD01506E2BE412B39B5C0399DA2DC33EF3C577A72A287EA9012A476104C")) &&
            MatchesAnimation(Path.Combine(target, motions), 22288212,
                "45BC9DBCA15B6B0A1CA556F9D8125004E77A87A8F71D532ACCC264F76CE71C42",
                "7739AF85CB217A355B4BC0D5BFA8AD45EA85B45318C2945080B44177BD542807"))
            return;
        var old = BND4.Read(Path.Combine(baseline, events)).Files.ToDictionary(f => Path.GetFileName(f.Name));
        var table = BND4.Read(Path.Combine(target, events));
        foreach (var name in new[] { "a00.tae", "a692.tae", "a693.tae", "a697.tae" })
        {
            var file = table.Files.Single(f => Path.GetFileName(f.Name) == name);
            var current = TAE.Read(file.Bytes);
            var original = TAE.Read(old[name].Bytes).Animations
                .Where(a => name != "a00.tae" || a.ID is >= 27000 and <= 27143).ToDictionary(a => a.ID);
            var count = 0;
            for (int i = 0; i < current.Animations.Count; i++)
                if (original.TryGetValue(current.Animations[i].ID, out var animation))
                {
                    current.Animations[i] = animation;
                    count++;
                }
            if (count == 0 || count != original.Count) throw new InvalidDataException($"Missing animations in {name}: {count}/{original.Count}");
            Console.WriteLine($"{name}: {count} classic actions");
            file.Bytes = current.Write();
        }
        var moves = BND4.Read(Path.Combine(target, motions));
        var source = BND4.Read(Path.Combine(baseline, motions)).Files.ToDictionary(f => f.ID);
        foreach (var id in new[] { 27100, 27110 })
            for (int i = 0; i < 4; i++)
            {
                var clip = moves.Files.Single(f => f.ID == 1000000000 + id + i);
                clip.Bytes = source[clip.ID].Bytes;
            }
        Write(Path.Combine(target, events), table);
        Write(Path.Combine(target, motions), moves);
        var temp = script + "." + Guid.NewGuid().ToString("N");
        try { File.WriteAllBytes(temp, patched); File.Move(temp, script, true); }
        finally { File.Delete(temp); }
    }
}
