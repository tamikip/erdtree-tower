using SoulsFormats;
using System.Xml.Linq;

// 拓展包导入的魔法 / 祷告没有主包那套带品质底的图标：合包时按品质（道具稀有度）叠上同一套底图，打成新图集，
// 并写出 spell-bg-icons.tsv（<道具编号>\t<图标编号>）供 DLL 切换。编号从 64989 往下排，紧挨 ProfileIcons.RewardBase。
static class SpellIcons {
    internal const string Table="spell-bg-icons.tsv", Prefix="SB_Icon_TowerImports_";
    const int Top=64989, Size=160, Cell=164, Cols=24, PerPage=288, Width=Cols*Cell+160;

    internal static (List<(TPF.Texture Texture,XElement Layout)> Pages,string[] Rows) Build(string root,Func<int,int?> rarity,byte[] header) {
        var details=File.ReadLines(Path.Combine(root,"reward-details.tsv")).Select(l=>l.Split('\t',3)).Where(p=>p.Length==3)
            .Where(p=>uint.TryParse(p[0],out _)).GroupBy(p=>uint.Parse(p[0])).ToDictionary(g=>g.Key,g=>int.Parse(g.Last()[1]));
        var spells=new List<(int id,int art,int tier)>();
        foreach(var line in File.ReadLines(Path.Combine(root,"reward-catalog.txt"))) {
            var p=line.Split('|');
            if(p[0] is not ("sorcery" or "incantation"))continue;
            int id=int.Parse(p[1]);
            // 导入条目的图标编号都带 2000000 前缀，主包自己的法术没有
            if(!details.TryGetValue(0x40000000u|(uint)id,out int art)||art<2000000||rarity(id) is not int tier)continue;
            if(!File.Exists(Path.Combine(root,"reward-icons",$"{art}.rgba"))){Console.WriteLine($"Spell icon artwork missing: {id} {art}");continue;}
            spells.Add((id,art,Math.Clamp(tier,0,3)));
        }
        // 同图同品质的法术共用一格
        var tiles=spells.Select(s=>(s.art,s.tier)).Distinct().Order().ToArray();
        int first=Top+1-tiles.Length;
        var index=tiles.Select((t,i)=>(t,i)).ToDictionary(p=>p.t,p=>first+p.i);
        var backgrounds=Enumerable.Range(0,4).Select(t=>Read(Path.Combine(root,"weapon-bg",$"weapon-bg-{t}.rgba"))).ToArray();
        var pages=new List<(TPF.Texture,XElement)>();
        for(int page=0;page*PerPage<tiles.Length;page++) {
            var slice=tiles.Skip(page*PerPage).Take(PerPage).ToArray();
            string name=$"{Prefix}{page:00}";
            int height=(slice.Length+Cols-1)/Cols*Cell;
            var pixels=new byte[Width*height*4];
            var layout=new XElement("TextureAtlas",new XAttribute("imagePath",name+".png"));
            for(int i=0;i<slice.Length;i++) {
                int x=i%Cols*Cell,y=i/Cols*Cell;
                var icon=WeaponBgAssets.Composite(backgrounds[slice[i].tier],Read(Path.Combine(root,"reward-icons",$"{slice[i].art}.rgba")));
                for(int row=0;row<Size;row++)Buffer.BlockCopy(icon,row*Size*4,pixels,((y+row)*Width+x)*4,Size*4);
                layout.Add(new XElement("SubTexture",new XAttribute("name",$"MENU_ItemIcon_{index[slice[i]]}.png"),
                    new XAttribute("x",x),new XAttribute("y",y),new XAttribute("width",Size),new XAttribute("height",Size),new XAttribute("half",0)));
            }
            var dds=WeaponBgAssets.BuildBc7Dds(header,pixels,Width,height);
            pages.Add((new TPF.Texture(name,102,0,dds,TPF.TPFPlatform.PC){Mipmaps=1},layout));
        }
        return (pages,spells.OrderBy(s=>s.id).Select(s=>$"{s.id}\t{index[(s.art,s.tier)]}").ToArray());
    }

    static byte[] Read(string path) {
        var bytes=File.ReadAllBytes(path);
        if(bytes.Length!=Size*Size*4)throw new InvalidDataException("Invalid artwork "+path);
        return bytes;
    }
}
