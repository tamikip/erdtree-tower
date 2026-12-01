using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using SoulsFormats;

// HansFix 失色战灰图标：Hans 提供的战技图标（本体战技），按 scene-assets/somber-ash-icons.tsv（战技号→图标号）
// 读 reward-icons/{图标号}.rgba（160x160 RGBA），在菜单贴图 01_common（hi、low，含 locales/* 下的语言主题）追加图集 SB_Icon_TowerSomberAshes。
// 战灰行的 iconId 由 somber-ashes 步骤按同一张表写入；没有图标的战技（DLC 等）用原武器图标。需要 Oodle（Windows）。
static class SomberIconAssets {
    const string Atlas="SB_Icon_TowerSomberAshes";
    const string IconList="somber-ash-icons.tsv";
    const int Columns=12;
    static int[] Icons(string input)=>File.ReadLines(Path.Combine(input,IconList)).Select(l=>l.Trim()).Where(l=>l.Length>0&&!l.StartsWith('#'))
        .Select(l=>int.Parse(l.Split('\t')[1])).Distinct().Order().ToArray();
    public static void PatchMenu(string input,string output) {
        if(Path.GetFullPath(input)==Path.GetFullPath(output))throw new Exception("Separate staging output required");
        var icons=Icons(input);
        if(icons.Length==0)throw new Exception("No somber ash icons");
        int rows=(icons.Length+Columns-1)/Columns,width=Columns*160,height=rows*160;
        var pixels=new byte[width*height*4];
        for(int i=0;i<icons.Length;i++) {
            var rgba=File.ReadAllBytes(Path.Combine(input,"reward-icons",$"{icons[i]}.rgba"));
            if(rgba.Length!=102400)throw new Exception($"Invalid somber ash icon {icons[i]}");
            for(int y=0;y<160;y++)for(int x=0;x<160;x++) {
                int src=(y*160+x)*4,dst=((i/Columns*160+y)*width+i%Columns*160+x)*4;
                pixels[dst]=rgba[src+2];pixels[dst+1]=rgba[src+1];pixels[dst+2]=rgba[src];pixels[dst+3]=rgba[src+3];
            }
        }
        var dds=new byte[128+pixels.Length];
        void U(int offset,uint value)=>BitConverter.GetBytes(value).CopyTo(dds,offset);
        U(0,0x20534444);U(4,124);U(8,0x100f);U(12,(uint)height);U(16,(uint)width);U(20,(uint)width*4);U(28,1);U(76,32);U(80,0x41);U(88,32);U(92,0xff0000);U(96,0xff00);U(100,0xff);U(104,0xff000000);U(108,0x1000);pixels.CopyTo(dds,128);
        var roots=new[]{""}.Concat(Directory.Exists(Path.Combine(input,"locales"))?Directory.GetDirectories(Path.Combine(input,"locales")).Select(d=>Path.Combine("locales",Path.GetFileName(d))):[]);
        foreach(var root in roots)foreach(var quality in new[]{"hi","low"}) {
            var relative=Path.Combine(root,"menu",quality);var dir=Path.Combine(input,relative);
            if(!File.Exists(Path.Combine(dir,"01_common.tpf.dcx"))||!File.Exists(Path.Combine(dir,"01_common.sblytbnd.dcx")))continue;var tpf=TPF.Read(Path.Combine(dir,"01_common.tpf.dcx"));var layout=BND4.Read(Path.Combine(dir,"01_common.sblytbnd.dcx"));
            foreach(var f in layout.Files.Where(f=>f.Name.EndsWith(".layout")&&!f.Name.EndsWith(Atlas+".layout"))) {
                var xml=XElement.Parse(Encoding.UTF8.GetString(f.Bytes));
                foreach(var e in xml.Elements())if(Regex.Match((string)e.Attribute("name")??"",@"MENU_ItemIcon_(\d+)") is var m&&m.Success&&icons.Contains(int.Parse(m.Groups[1].Value)))throw new Exception($"Icon ID collision {m.Groups[1].Value} in {f.Name}");
            }
            var originalTextures=tpf.Textures.Where(t=>t.Name!=Atlas).ToArray();var originalLayouts=layout.Files.Where(f=>!f.Name.EndsWith(Atlas+".layout")).ToArray();
            tpf.Textures.RemoveAll(t=>t.Name==Atlas);layout.Files.RemoveAll(f=>f.Name.EndsWith(Atlas+".layout"));
            tpf.Textures.Add(new TPF.Texture(Atlas,9,0,dds,TPF.TPFPlatform.PC){Mipmaps=1});
            var xmlOut=new XElement("TextureAtlas",new XAttribute("imagePath",Atlas+".png"));
            for(int i=0;i<icons.Length;i++)xmlOut.Add(new XElement("SubTexture",new XAttribute("name",$"MENU_ItemIcon_{icons[i]}.png"),new XAttribute("x",i%Columns*160),new XAttribute("y",i/Columns*160),new XAttribute("width",160),new XAttribute("height",160),new XAttribute("half",0)));
            var template=layout.Files.First(f=>f.Name.EndsWith(".layout"));
            var name=template.Name[..(template.Name.LastIndexOf('\\')+1)]+Atlas+".layout";
            layout.Files.Add(new BinderFile(template.Flags,layout.Files.Max(f=>f.ID)+1,name,Encoding.UTF8.GetBytes(xmlOut.ToString())){CompressionInfo=template.CompressionInfo});
            var dest=Path.Combine(output,relative);Directory.CreateDirectory(dest);
            tpf.Write(Path.Combine(dest,"01_common.tpf.dcx"));layout.Write(Path.Combine(dest,"01_common.sblytbnd.dcx"));
            var check=TPF.Read(Path.Combine(dest,"01_common.tpf.dcx"));var checkLayout=BND4.Read(Path.Combine(dest,"01_common.sblytbnd.dcx"));
            foreach(var t in originalTextures)if(!check.Textures.Single(x=>x.Name==t.Name).Bytes.SequenceEqual(t.Bytes))throw new Exception($"Unrelated texture changed: {relative} {t.Name} format={t.Format} {t.Bytes.Length}->{check.Textures.Single(x=>x.Name==t.Name).Bytes.Length}");
            foreach(var f in originalLayouts)if(!checkLayout.Files.Single(x=>x.ID==f.ID).Bytes.SequenceEqual(f.Bytes))throw new Exception("Unrelated layout changed");
            if(!check.Textures.Single(t=>t.Name==Atlas).Bytes.SequenceEqual(dds))throw new Exception("Somber ash atlas roundtrip failed");
            Console.WriteLine($"{relative}: {icons.Length} somber ash icons added ({width}x{height}), existing resources preserved");
        }
    }
}
