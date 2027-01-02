using SoulsFormats;

static class QualityVariant
{
    static readonly string[] Damage = ["Physics", "Magic", "Fire", "Thunder", "Dark"];
    static readonly string[] Scaling = ["correctStrength", "correctAgility", "correctMagic", "correctFaith", "correctLuck"];

    public static PARAM.Row Build(PARAM.Row source, int id, int tier, int price)
    {
        if (tier is < 0 or > 3) throw new InvalidDataException($"Invalid weapon tier {tier}");
        var row = new PARAM.Row(source) { ID = id };
        void Set(string key, double value) => row[key].Value = Convert.ChangeType(value, row[key].Value.GetType());
        Set("rarity", tier);
        Set("sellValue", price);
        foreach (var cell in row.Cells)
            if (cell.Def.InternalName.StartsWith("originEquipWep") && Convert.ToInt32(cell.Value) >= 0)
                cell.Value = id;
        foreach (var type in Damage)
        {
            string key = "attackBase" + type;
            Set(key, Math.Clamp(Math.Round(Convert.ToInt32(source[key].Value) * (1 + tier * 0.08)), 0, 65535));
        }
        foreach (string key in Scaling) Set(key, Convert.ToDouble(source[key].Value) * (1 + tier * 0.06));
        return row;
    }
}
