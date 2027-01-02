using SoulsFormats;
using System.Security.Cryptography;

static class DiscShield
{
    static readonly int[] Animations = [40000,40040,40030,40005,40045,40035];

    static bool Valid(TAE data)
    {
        if (data.Animations.Count != Animations.Length) return false;
        for (int i = 0; i < Animations.Length; i++)
        {
            var a = data.Animations.SingleOrDefault(a => a.ID == Animations[i]);
            if (a == null) return false;
            var shots = a.Events.Where(e => e.Type == 2).ToArray();
            if (shots.Length != 2) return false;
            for (int j = 0; j < 2; j++)
            {
                if (!shots.Any(e => {
                    var bytes = e.GetParameterBytes(false);
                    return BitConverter.ToInt32(bytes,8) == 6770 + i + 1000*j &&
                        BitConverter.ToUInt16(bytes,14) == 917+j &&
                        Math.Abs(e.StartTime - 20f/30) < .001f && Math.Abs(e.EndTime - .7f) < .001f;
                })) return false;
            }
        }
        return true;
    }

    // Keep SHS timing, costs and cancels. Only the two gated projectile events come from ERTE.
    public static bool Apply(BND4 binder, bool repair)
    {
        var file = binder.Files.Single(f => Path.GetFileName(f.Name) == "a948.tae");
        var data = TAE.Read(file.Bytes);
        if (Valid(data)) return false;
        if (!repair || Convert.ToHexString(SHA256.HashData(file.Bytes)) is not
            ("7B28F06031B717978316F905BE7A251D368E3355E957D3D19CF07D7D8EA84BF4" or
             "D4C2A9150B31C241912C3D66DFDBCCAE2D3EBCF1B322A85A65298C7C0624CDF7"))
            throw new InvalidDataException("Missing or conflicting disc shield events a948");
        for (int i = 0; i < Animations.Length; i++)
        {
            var anim = data.Animations.Single(a => a.ID == Animations[i]);
            var shot = anim.Events.Single(e => e.Type == 2);
            var bytes = shot.GetParameterBytes(false).ToArray();
            if (BitConverter.ToInt32(bytes,8) != 6770+i || BitConverter.ToInt32(bytes,12) != 0)
                throw new InvalidDataException($"Unexpected shield shot {anim.ID}");
            var ghiza = shot.GetClone(false);
            BitConverter.GetBytes((ushort)917).CopyTo(bytes,14);
            shot.SetParameterBytes(false,bytes,false);
            var alt = bytes.ToArray();
            BitConverter.GetBytes(7770+i).CopyTo(alt,8);
            BitConverter.GetBytes((ushort)918).CopyTo(alt,14);
            ghiza.SetParameterBytes(false,alt,false);
            anim.Events.Insert(anim.Events.IndexOf(shot)+1,ghiza);
        }
        file.Bytes = data.Write();
        if (!Valid(TAE.Read(file.Bytes))) throw new InvalidDataException("Disc shield event readback failed");
        Console.WriteLine("Restored both disc shield projectile routes on six animations");
        return true;
    }
}
