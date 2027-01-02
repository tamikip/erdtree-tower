using SoulsFormats;

static class HaloScythe
{
    public static bool Repair(BND4 binder)
    {
        var file = binder.Files.SingleOrDefault(f => Path.GetFileName(f.Name) == "a851.tae");
        if (file == null) return false;
        var table = TAE.Read(file.Bytes);
        bool changed = false;
        foreach (var anim in table.Animations.Where(a => a.ID is 40000 or 40010 or 40020))
        {
            int judge = 3901 + (int)(anim.ID - 40000);
            if (!anim.Events.Any(e => e.Type == 1 && BitConverter.ToInt32(e.GetParameterBytes(false), 8) == judge - 1))
                continue;
            foreach (var shot in anim.Events.Where(e => e.Type == 2))
            {
                var data = shot.GetParameterBytes(false).ToArray();
                if (data.Length < 12 || BitConverter.ToInt32(data) != 10130 || BitConverter.ToInt32(data, 8) != 3414)
                    continue;
                BitConverter.GetBytes(80).CopyTo(data, 0);
                BitConverter.GetBytes(judge).CopyTo(data, 8);
                shot.SetParameterBytes(false, data, false);
                changed = true;
            }
        }
        if (changed) file.Bytes = table.Write();
        return changed;
    }
}
