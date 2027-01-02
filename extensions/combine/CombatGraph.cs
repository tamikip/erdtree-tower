using SoulsFormats;
using System.IO.Compression;
using System.Security.Cryptography;
using System.Text;

static class CombatGraph
{
    internal const string MainBow = "D95132E15CF6FABFB96BD47A1561D39902A6DC36E843389F962F22B44A78BCE1";
    const string ShsBow = "A3AC32C46882893A113D7CA93182CEB4B021522FC2DE534E841E20792E9359C9";
    const string Shs5Bow = "71333D3CCAEEA72EB800E0C3C7E228FA1BF8DCE051F003BAA4053F68053B461C";
    internal const string MainRouted = "02113FD38C15F8381D15B0E02FEF32CD0C925AB45A10B953B4B81802C0967CA3";
    const string ShsRouted = "10FE4C47D1FC8A49FF6EA9AEF1E5D0AA3DDA7DF6DD1A1D1227CB81FE22D84D94";
    const string Shs5Routed = "B1AD7E21277751020E3C2EAFB259990DD05FE13B0888ED532BBCC7096D36967A";
    internal const string MainControls = "4781F41EDAF87B78890674665D8C8FF42CB621704EEE5B7D35DDAB8ADB55F666";
    const string ShsControls = "17AF6766DE9D868AEEFD309D1E0396F8D6105F9B3BC532223D34FF8544EAE8BA";
    const string Shs5Controls = "7D3AD06170BC54FFDF47D8E84BB13D6DE5A1F5C27A4B6CC01193FC2890B9D194";
    internal const string MainSplit = "929F68166F97B3E0FB9F2626063F3C3D613CC48F1A57E798DF52AD99C6757B57";
    const string ShsSplit = "2CF1AD3001B645E40FCB8ACD551DF885E557FE7E12AAB809F3412DE2763C0F29";
    const string Shs5Split = "92685884EC97CE8BFCA02D178573053678567A1E7B517C3CA5263B7B6FEA4A53";
    const string Behavior = "chr/c0000.behbnd.dcx";
    const int Player = 7000500;

    const string Shs5Before = "939F43FB46C6F66F1789CE8B9BE22A389AB86B72C548578AFF0CCB055066FA55";
    const string Shs5Previous = "0A7CA2904AFB6285FB783EB4AD44F6E7F1679F8A4E10923D0C5F5A119F4BA6A7";
    const string Shs5After = "9647CAEE79CCB02A56B6C9B227399F890C9CF3EAF4C2136A65C0AE2F79113357";
    static (string before, string previous, string after, string script) Expected(string pack, string version) => pack switch
    {
        "erte-convergence" => ("915D9E64840130B48256CF8566338EED525062671580B0B29C6ABC698A25C031",
            "887AFE6D9A1C8A4EBC55988D09219EB3FBFC998BD6081014528009DC085277F3",
            "549172097B2D5C33B99BF38E5FBCC587CFBA62E1A09C3A6D8632075B7BFD1A8F", MainSplit),
        "erte-convergence-shs" when version is Shs5Before or Shs5Previous or Shs5After =>
            (Shs5Before, Shs5Previous, Shs5After, Shs5Split),
        "erte-convergence-shs" => ("6E26AED38224B02A2D9CF00CC27C0FF448EBCC4226BB74C2789170E3CCB2A6AC",
            "52A9380E9803E2BAAF426E00A3F757911B75C231B757AC684CDC5DDD14CA1B9B",
            "8BEF6FD34C99E3DDF217D6C8A326FA7449ED06A608254F79B56DB267A965E3D4", ShsSplit),
        _ => throw new ArgumentException(pack)
    };

    static string Hash(byte[] bytes) => Convert.ToHexString(SHA256.HashData(bytes));

    public static void Check(string primary, string root, string pack)
    {
        var src = Path.Combine(primary, Behavior);
        var dst = Path.Combine(root, Behavior);
        string controls = Hash(File.ReadAllBytes(Path.Combine(root, "action/script/c0000.hks")));
        // Standalone verification can run without Oodle for the known KRAK-compressed main profile.
        if (pack == "erte-convergence" && controls == MainSplit &&
            Hash(File.ReadAllBytes(src)) == "99F4351503DAFE3554D6150FF49F8D6BE41BD875080F99BB302F8DD32B76E347" &&
            Hash(File.ReadAllBytes(dst)) == "92BB7B435DB8490C641B9074B01EE057113ECEB0D9BF39E699CA295FA8FE06C1")
            return;
        var source = BND4.Read(src).Files;
        var target = BND4.Read(dst).Files;
        var version = Hash(source.Single(f => f.ID == Player).Bytes);
        var (before, _, after, script) = Expected(pack, version);
        if (controls != script ||
            version != before ||
            Hash(target.Single(f => f.ID == Player).Bytes) != after ||
            source.Count != target.Count || source.Zip(target).Any(p =>
                p.First.ID != p.Second.ID || p.First.Name != p.Second.Name || p.First.Flags != p.Second.Flags ||
                p.First.ID != Player && !p.First.Bytes.AsSpan().SequenceEqual(p.Second.Bytes)))
            throw new InvalidDataException($"Player behavior or script mismatch: {pack}");
    }

#if !VERIFY_ONLY
    static byte[] Expand(byte[] original, string pack)
    {
        using var resource = typeof(CombatGraph).Assembly.GetManifestResourceStream(pack + ".br")
            ?? throw new InvalidDataException($"Missing player behavior patch: {pack}");
        using var reader = new BinaryReader(new BrotliStream(resource, CompressionMode.Decompress));
        int size = reader.ReadInt32();
        if (size is <= 0 or > 32*1024*1024) throw new InvalidDataException(pack);
        var output = new byte[size];
        int pos = 0;
        while (pos < size)
        {
            int n = reader.ReadInt32();
            if (n == 0 || n < pos-size || n > size-pos) throw new InvalidDataException(pack);
            if (n > 0) original.AsSpan(reader.ReadInt32(), n).CopyTo(output.AsSpan(pos));
            else reader.BaseStream.ReadExactly(output.AsSpan(pos, -n));
            pos += Math.Abs(n);
        }
        if (reader.BaseStream.ReadByte() != -1) throw new InvalidDataException(pack);
        return output;
    }

    static byte[] Bow(byte[] input)
    {
        string text = Encoding.UTF8.GetString(input);
        string nl = text.Contains("\r\n") ? "\r\n" : "\n";
        const string step = " or (arts_id == 344 and TowerArtMode(arts_id) == \"step\")";
        const string move = "elseif (arts_id == 155 or arts_id == 156)";
        const string follow = "if arts_id == 155 or arts_id == 156 then";
        const string dispatch = "if to_state_event ~= nil then";
        const string empty = "if c_SwordArtsID == 344 and TowerArtMode(344) == \"step\" and env(IsOutOfAmmo, c_SwordArtsHand) == TRUE then sel = 1 end";
        int pos = text.IndexOf(follow, StringComparison.Ordinal);
        if (pos < 0) throw new InvalidDataException("Unknown rolling arts script");
        return Encoding.UTF8.GetBytes(text.Insert(pos + follow.Length - 5, step)
            .Replace(move, move[..^1] + step + ")").Replace(dispatch, empty + nl + "    " + dispatch));
    }

    static byte[] RoutedControls(byte[] input, bool main)
    {
        if (Hash(input) is not (MainBow or ShsBow or Shs5Bow)) input = Bow(input);
        string text = Encoding.UTF8.GetString(input);
        string nl = text.Contains("\r\n") ? "\r\n" : "\n";
        const string blade = "    route(148, 24, \"blend\", 107)";
        string category = main ? "function GetSwordArtsDiffCategory(artID, idleCat, wepCat)" : "function TowerArtCategory(id, idle, category)";
        string id = main ? "artID" : "id";
        return Encoding.UTF8.GetBytes(text.Replace(blade, blade + nl + "    route(148, 25, \"trick\", 748)")
            .Replace(category, category + nl + $"    if {id} == 148 and TowerArtMode({id}) == \"trick\" then return 2 end"));
    }

    static byte[] Controls(byte[] input, bool main)
    {
        var hash = Hash(input);
        if (hash is not (MainRouted or ShsRouted or Shs5Routed))
        {
            input = RoutedControls(input, main);
            hash = Hash(input);
        }
        if (main ? hash != MainRouted : hash is not (ShsRouted or Shs5Routed))
            throw new InvalidDataException("Unknown routed player controls");
        string text = Encoding.UTF8.GetString(input);
        string nl = text.Contains("\r\n") ? "\r\n" : "\n";
        // Several ERTE skills share these IDs. Only the original weapon / action pairs use the combo.
        const string combo = """
function TowerComboArt(id)
    if id == 318 then return true end
    if id ~= 379 and id ~= 266 and id ~= 299 and id ~= 390 then return false end
    local category = env(GetEquipWeaponCategory, c_SwordArtsHand)
    local special = env(GetEquipWeaponSpecialCategoryNumber, c_SwordArtsHand)
    return id == 379 and category == 29 and special == 979
        or id == 266 and category == 60 and special == 866
        or id == 299 and category == 33 and special == 899
        or id == 390 and category == 62 and special == 990
end
""";
        const string entry = "function GetSwordArtInfo()";
        text = text.Replace("route(124, 29, \"stance\", 724)", "route(379, 29, \"stance\", 979)")
            .Replace("route(340, 62, \"stance\", 940)", "route(390, 62, \"stance\", 990)");
        if (main)
        {
            // ERTE repeats the R1 selector for each skill, resetting the previous result every time.
            int first = text.IndexOf("    if button == ACTION_ARM_R1 then --ERTE NEW Darkeater", StringComparison.Ordinal);
            int last = text.IndexOf("    if c_SwordArtsID == 344 and TowerArtMode(344)", first, StringComparison.Ordinal);
            text = text.Remove(first, last - first).Replace(
                "if c_SwordArtsID == 318 and IsNodeActive(\"DrawStanceRightAttackLight_Selector\") == TRUE then",
                """
if ((c_SwordArtsID == 318 or c_SwordArtsID == 121 or c_SwordArtsID == 153 or c_SwordArtsID == 374
            or c_SwordArtsID == 346 or c_SwordArtsID == 377) and IsNodeActive("DrawStanceRightAttackLight_Selector") == TRUE)
            or ((c_SwordArtsID == 307 or c_SwordArtsID == 295) and IsNodeActive("DrawStanceRightAttackHeavy_Selector") == TRUE) then
""".ReplaceLineEndings(nl))
                .Replace("[379] = {FALSE, FALSE, TRUE},", "[379] = {TRUE, FALSE, TRUE}," + nl + "    [390] = {TRUE, FALSE, TRUE},");
        }
        int light = text.IndexOf("function DrawStanceRightAttackLight_onUpdate()", StringComparison.Ordinal);
        int follow = text.IndexOf("if c_SwordArtsID == 318 then", light, StringComparison.Ordinal);
        int effect = text.IndexOf(", 100054) == TRUE then", follow, StringComparison.Ordinal);
        int body = text.IndexOf(nl, effect, StringComparison.Ordinal);
        // Leave the second vanilla-only branch in the ERTE primary alone.
        string head = text[..body].Replace(entry, combo.ReplaceLineEndings(nl) + nl + nl + entry)
            .Replace("c_SwordArtsID == 318", "TowerComboArt(c_SwordArtsID)")
            .Replace("artsID == 318", "TowerComboArt(artsID)");
        text = head + nl +
            "            if c_SwordArtsID == 379 or c_SwordArtsID == 390 then SetSwordArtsPointInfo(ACTION_ARM_R1, TRUE) end" + text[body..];
        void Before(string function, string marker, string code)
        {
            int begin = text.IndexOf("function " + function + "(", StringComparison.Ordinal);
            int end = begin < 0 ? -1 : text.IndexOf(nl + "function ", begin, StringComparison.Ordinal);
            int at = end < 0 ? -1 : text.IndexOf("    " + marker, begin, end - begin, StringComparison.Ordinal);
            if (at < 0) throw new InvalidDataException($"Missing player action: {function} {marker}");
            text = text.Insert(at, code.ReplaceLineEndings(nl) + nl);
        }
        Before("IsEnableSpecialAttack", "if sp_kind == 254", """
    if kind == 62 and env(GetEquipWeaponSpecialCategoryNumber, hand) == 990 then return TRUE end
""");
        Before("ExecDamage", "local attack_dir =", """
    if c_SwordArtsID == 299 and env(GetSpEffectID, 100510) == TRUE and TowerComboArt(299) then
        ExecEventAllBody("W_SwordArtsOneShotShieldLeft_Cancel")
        act(AddSpEffect, 5635)
        ResetDamageCount()
        return TRUE
    end
""");
        Before("SwordArtsOneShot_onUpdate", "if c_SwordArtsID == 157", """
    if c_SwordArtsID == 299 and TowerComboArt(299) then
        if env(GetSpEffectID, 100058) == TRUE then
            r1 = "W_DrawStanceRightAttackLight"
            b1 = r1
        end
        if env(GetSpEffectID, 100059) == TRUE then
            r2 = "W_DrawStanceRightAttackHeavy"
            b2 = r2
        end
    end
""");
        Before("SwordArtsOneShotShieldLeft_Cancel_onUpdate", "if ArtsCommonFunction(", """
    if c_SwordArtsID == 299 and TowerComboArt(299) then
        if env(GetSpEffectID, 100058) == TRUE and env(ActionRequest, ACTION_ARM_R1) == TRUE then
            ExecEventAllBody("W_DrawStanceRightAttackLight")
            return
        elseif env(GetSpEffectID, 100059) == TRUE and env(ActionRequest, ACTION_ARM_R2) == TRUE then
            ExecEventAllBody("W_DrawStanceRightAttackHeavy")
            return
        end
    end
""");
        const string heavy = "DrawStanceRightAttackHeavy_onUpdate";
        Before(heavy, "if c_SwordArtsID == 372", """
    local hammer = c_SwordArtsID == 299 and TowerComboArt(299)
    if hammer and (env(IsAnimEnd, 0) == TRUE or
        env(GetSpEffectID, 100670) == TRUE and env(IsTruelyLanding) == TRUE) then
        ExecEventAllBody("W_SwordArtsLoopEnd")
        return
    end
""");
        Before(heavy, main ? "if env(IsAnimEnd, 0)" : "if env(339, 0)", """
    if hammer and env(ActionDuration, ACTION_ARM_R2) <= 0 then
        if env(GetSpEffectID, 100285) == TRUE then
            ExecEventAllBody("W_SwordArtsChargeCancelEarly")
            return
        elseif env(GetSpEffectID, 100286) == TRUE then
            ExecEventAllBody("W_SwordArtsChargeCancelLate")
            return
        end
    end
""");
        return Encoding.UTF8.GetBytes(text);
    }

    static byte[] SplitControls(byte[] input, bool main)
    {
        if (Hash(input) is not (MainControls or ShsControls or Shs5Controls)) input = Controls(input,main);
        if (main ? Hash(input) != MainControls : Hash(input) is not (ShsControls or Shs5Controls))
            throw new InvalidDataException("Unknown combined player controls");
        var text = Encoding.UTF8.GetString(input);
        string nl = text.Contains("\r\n") ? "\r\n" : "\n";
        var routes = new StringBuilder();
        foreach (var r in ActionSlots.Rules)
        {
            if (r.Group != ActionSlots.Destination(r.Group)) continue;
            string keys = string.Join(",",r.Weapons.Select(w=>$"[{w}]=true"));
            string slot(bool use, int index) => use ? index.ToString() : "nil";
            routes.Append($"    [{r.Group-600}]={{{slot(r.Offsets.Contains(0),9)},{slot(r.Offsets.Any(k=>k is 10 or 20),5)},{slot(r.Offsets.Contains(1),3)},")
                .Append(r.Gem ? "true" : "false").Append(",{").Append(keys).Append("}},\n");
        }
        const string split = """
do
local slots = {
RULES}
function TowerSplitArt(id, hand)
    local row = slots[id]
    if not row then return nil end
    hand = hand or c_SwordArtsHand
    local key = env(GetEquipWeaponCategory, hand) * 1000 + env(GetEquipWeaponSpecialCategoryNumber, hand)
    if (row[5][key] == true) == row[4] then return nil end
    return row
end
function TowerMoonEnchant()
    return env(GetSpEffectID, 100114) == FALSE and env(GetSpEffectID, 100109) == FALSE and env(GetSpEffectID, 1441500) == FALSE
end
function TowerArtSlot(kind, fallback)
    local id = c_SwordArtsID
    if id == 165 and kind <= 2 then
        local category = env(GetEquipWeaponCategory, c_SwordArtsHand)
        local special = env(GetEquipWeaponSpecialCategoryNumber, c_SwordArtsHand)
        if category == 35 and special == 140 then return 1 end
        if category == 37 and special == 206 then return 2 end
    end
    local row = TowerSplitArt(id)
    if not row then return fallback end
    if kind == 4 then
        if id == 139 and c_Style == HAND_RIGHT_BOTH then return 5 end
        return fallback
    end
    if id == 1 and kind == 1 then return env(GetSpEffectID, 1886) == TRUE and 9 or 3 end
    if id == 7 and kind <= 2 then
        local first = env(GetEquipWeaponCategory, c_SwordArtsHand) == 32
        if kind == 1 then return first and 9 or 10 end
        return first and 5 or 6
    end
    if id == 295 and kind == 1 and TowerMoonEnchant() then return 1 end
    if id == 343 and c_Style ~= HAND_RIGHT_BOTH and c_Style ~= HAND_LEFT_BOTH then
        if kind == 3 then return 5 end
        return 1
    end
    if id == 320 and kind ~= 3 and env(GetSpEffectID, 2102) == TRUE then return 1 end
    if id == 148 and TowerArtMode(id) == "trick" then return fallback end
    if (id == 87 or id == 271) and fallback == 1 then return fallback end
    return row[kind] or fallback
end
end

""";
        const string start = "function TowerSingleArt(id)";
        const string blend = "function IsHalfBlendArts(arts_id, hand)";
        const string mode = "function TowerArtMode(id, hand)";
        text = text.Replace(start,split.Replace("RULES",routes.ToString()).ReplaceLineEndings(nl)+nl+start)
            .Replace(blend,blend+nl+"    if arts_id == 295 and TowerSplitArt(arts_id, hand) then return TowerMoonEnchant() and TRUE or FALSE end")
            .Replace("route(121, 34, \"attack\", 0)",$"route({ActionSlots.FlailGroup-600}, 34, \"attack\", 0)")
            .Replace("index == 121 and TowerArtMode(index)",$"index == {ActionSlots.FlailGroup-600} and TowerArtMode(index)")
            .Replace("if c_SwordArtsID == 25 and env(",$"if (c_SwordArtsID == 25 or c_SwordArtsID == {ActionSlots.FlailGroup-600}) and env(")
            .Replace(mode,mode+nl+"    if id == 87 and TowerSplitArt(id, hand) then return \"normal\" end"+nl+
                "    if id == 149 and TowerSplitArt(id, hand) and env(GetEquipWeaponCategory, hand or c_SwordArtsHand) == 35 then return \"stance\" end"+nl+
                "    if id == 290 and TowerSplitArt(id, hand) and (env(GetSpEffectID, 3011) == TRUE or env(GetSpEffectID, 3013) == TRUE) then return \"step\" end");
        foreach (var (key,variable,kind) in new[]{("OneShot","arts_idx",1),("OneShotCombo","combo_idx",2),("Charge","arts_idx",3),("OneShotShield","arts_idx",4)})
        {
            string prefix = $"SetVariable(\"SwordArts{key}Category\", ";
            text = text.Replace(prefix+variable+")",prefix+$"TowerArtSlot({kind}, {variable}))");
        }
        return Encoding.UTF8.GetBytes(text);
    }

    public static void Apply(string root, string pack, bool repair)
    {
        string path = Path.Combine(root, Behavior);
        string script = Path.Combine(root, "action/script/c0000.hks");
        var binder = BND4.Read(path);
        var player = binder.Files.Single(f => f.ID == Player);
        string version = Hash(player.Bytes);
        var (before, previous, after, controls) = Expected(pack, version);
        byte[] input = File.ReadAllBytes(script);
        bool edit = Hash(input) != controls;
        if (version == after && !edit) return;
        if (!repair || version != before && version != previous && version != after)
            throw new InvalidDataException($"Missing or incompatible player behavior or controls: {pack} {version}");
        var output = edit ? SplitControls(input, pack == "erte-convergence") : input;
        if (Hash(output) != controls) throw new InvalidDataException($"Unsupported player script: {pack} {Hash(input)}");
        if (version != after)
        {
            var resource = before == Shs5Before ? pack + "-v05" : pack;
            player.Bytes = Expand(player.Bytes, version == previous ? resource + "-upgrade" : resource);
            if (Hash(player.Bytes) != after) throw new InvalidDataException($"Invalid behavior patch: {pack}");
            ClassicCombat.Write(path, binder);
        }
        if (edit) ProfileAssets.Replace(script, tmp => File.WriteAllBytes(tmp, output));
        Console.WriteLine($"Player actions restored: {pack}");
    }
#endif
}
