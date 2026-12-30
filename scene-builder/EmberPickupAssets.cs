using System.Text;
using System.Text.RegularExpressions;
using System.Xml.Linq;
using SoulsFormats;

static class EmberPickupAssets {
    const int GoodsBase=9900000,IconBase=65000;
    // 65070–65080 belong to TowerRelics.
    static int Icon(int index)=>IconBase+index+(index>=70?11:0);
    const string Atlas="SB_Icon_TowerEmbers";
    public static void Build(string input,string output,bool iconsOnly=false) {
        var source=File.ReadAllText("src/embers.rs");
        var order=Regex.Match(source,@"pub const ALL:[^=]+?=\[(.*?)\];",RegexOptions.Singleline).Groups[1].Value;
        var keys=Regex.Matches(order,@"Self::(\w+)").Select(m=>m.Groups[1].Value).ToArray();
        var names=Regex.Matches(source,@"Self::(\w+)=>""([^""]+)""").GroupBy(m=>m.Groups[1].Value).ToDictionary(g=>g.Key,g=>g.First().Groups[2].Value);
        if(keys.Length!=86||keys.Distinct().Count()!=86||keys[85]!="AshLegacy"||keys[84]!="Wellspring"||keys[61]!="FoolSleeve"||keys[75]!="FoolLastCard"||keys[45]!="Unseen"||keys[46]!="Plague"||keys[47]!="FatalDance"||keys[48]!="Mikiri"||keys[49]!="Shatter"||keys[50]!="PhysicalArrow"||keys[51]!="CrossFletch"||keys[52]!="LightString"||keys[53]!="HawkLeap"||keys[54]!="DestinedEye"||keys[55]!="SilentEye"||keys[56]!="Seeker"||keys[57]!="Featherfall"||keys[58]!="Quiver"||keys[59]!="Convergence"||keys[60]!="ShieldParry"||keys[36]!="FrostShackle"||keys[37]!="Tent"||keys[38]!="Capture"||keys[39]!="Glintblade"||keys[40]!="Mind"||keys[41]!="Phalanx"||keys[42]!="HeavyCast"||keys[43]!="HunterMark"||keys[44]!="VenomFletch"||keys.Any(k=>!names.ContainsKey(k)))throw new Exception("Ember catalogue mismatch");
        int Index(int i)=>i>=36?i+1:i;
        int ArtCount=Index(keys.Length-1)+1;
        Directory.CreateDirectory(output);
        var reg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(input,"regulation.bin"));
        var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)=="EquipParamGoods");
        var goods=PARAM.Read(file.Bytes);
        var defs=Environment.GetEnvironmentVariable("TOWER_PARAMDEFS")??"../../work/SoulsRandomizers/diste/Defs";
        var def=PARAMDEF.XmlDeserialize(Path.Combine(defs,"EquipParamGoods.xml"));goods.ApplyParamdef(def);
        var unrelated=PARAM.Read(file.Bytes);unrelated.ApplyParamdef(def);
        var targets=Enumerable.Range(0,keys.Length).SelectMany(i=>new[]{GoodsBase+Index(i),(GoodsBase+Index(i))&0x7fffff}).ToHashSet();
        unrelated.Rows.RemoveAll(r=>targets.Contains(r.ID));
        unrelated.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));
        var baseline=unrelated.Write();
        void Set(PARAM.Row row,string key,int value)=>row[key].Value=Convert.ChangeType(value,row[key].Value.GetType());
        for(int i=0;i<keys.Length;i++) {
            var old=goods.Rows.SingleOrDefault(r=>r.ID==GoodsBase+Index(i));
            var receipt=goods.Rows.SingleOrDefault(r=>r.ID==((GoodsBase+Index(i))&0x7fffff));
            if(receipt!=null) {
                if(receipt.Name?.Contains("ember",StringComparison.OrdinalIgnoreCase)!=true)throw new Exception($"Receipt collision {receipt.ID}: {receipt.Name}");
                Set(receipt,"iconId",Icon(Index(i)));
            }
            if(iconsOnly) {
                if(old?.Name?.Contains("ember",StringComparison.OrdinalIgnoreCase)!=true||receipt==null)throw new Exception($"Missing ember rows {keys[i]}: {old?.Name} / {receipt?.Name}");
                Set(old,"iconId",Icon(Index(i)));
                continue;
            }
            if(old!=null&&old.Name!="Tower ember display "+keys[i])throw new Exception("Goods ID collision");
            if(old!=null)goods.Rows.Remove(old);
            var row=new PARAM.Row(old??goods.Rows.Single(r=>r.ID==10000)){ID=GoodsBase+Index(i),Name="Tower ember display "+keys[i]};
            if(old==null)foreach(var (key,value) in new[]{("refId_default",-1),("refId_1",-1),("showDialogCondType",1),("showLogCondType",0),("isEquip",0),("enable_live",0),("isDrop",0)})Set(row,key,value);
            Set(row,"iconId",Icon(Index(i)));
            goods.Rows.Add(row);
        }
        goods.Rows.Sort((a,b)=>a.ID.CompareTo(b.ID));file.Bytes=goods.Write();
        SoulsFormats.Cryptography.RegulationDecryptor.EncryptERRegulation(Path.Combine(output,"regulation.bin"),reg);
        var checkReg=SoulsFormats.Cryptography.RegulationDecryptor.DecryptERRegulation(Path.Combine(output,"regulation.bin"));
        foreach(var original in reg.Files)if(!original.Bytes.SequenceEqual(checkReg.Files.Single(f=>f.Name==original.Name).Bytes))throw new Exception("Regulation roundtrip mismatch");
        var checkGoods=PARAM.Read(checkReg.Files.Single(f=>f.Name==file.Name).Bytes);checkGoods.ApplyParamdef(def);
        for(int i=0;i<keys.Length;i++){var r=checkGoods.Rows.Single(r=>r.ID==GoodsBase+Index(i));if(Convert.ToInt32(r["iconId"].Value)!=Icon(Index(i))||Convert.ToInt32(r["showDialogCondType"].Value)!=1)throw new Exception("Invalid display goods");}
        foreach(var row in checkGoods.Rows.Where(r=>targets.Contains(r.ID)))
            if(Convert.ToInt32(row["iconId"].Value)!=Icon((row.ID&0x7fffff)-(GoodsBase&0x7fffff)))throw new Exception($"Invalid icon {row.ID}");
        checkGoods.Rows.RemoveAll(r=>targets.Contains(r.ID));
        if(!checkGoods.Write().SequenceEqual(baseline))throw new Exception("Unrelated goods changed");
        var iconIds=Enumerable.Range(0,ArtCount).Select(Icon).ToHashSet();
        foreach(var quality in new[]{"hi","low"}) {
            var dir=Path.Combine(input,"menu",quality);var tpf=TPF.Read(Path.Combine(dir,"01_common.tpf.dcx"));var layout=BND4.Read(Path.Combine(dir,"01_common.sblytbnd.dcx"));
            foreach(var f in layout.Files.Where(f=>f.Name.EndsWith(".layout")&&!f.Name.EndsWith(Atlas+".layout"))) {
                var xml=XElement.Parse(Encoding.UTF8.GetString(f.Bytes));
                foreach(var e in xml.Elements())if(Regex.Match((string)e.Attribute("name")??"",@"MENU_ItemIcon_(\d+)") is var m&&m.Success&&iconIds.Contains(int.Parse(m.Groups[1].Value)))throw new Exception("Native icon ID collision");
            }
            var originalTextures=tpf.Textures.Where(t=>t.Name!=Atlas).ToArray();var originalLayouts=layout.Files.Where(f=>!f.Name.EndsWith(Atlas+".layout")).ToArray();
            tpf.Textures.RemoveAll(t=>t.Name==Atlas);layout.Files.RemoveAll(f=>f.Name.EndsWith(Atlas+".layout"));
            int height=((ArtCount+7)/8)*160;
            var pixels=new byte[1280*height*4];
            for(int i=0;i<ArtCount;i++) {
                var rgba=File.ReadAllBytes(Path.Combine(input,"reward-icons",$"{990000+i}.rgba"));
                if(rgba.Length!=102400)throw new Exception("Invalid ember artwork");
                for(int y=0;y<160;y++)for(int x=0;x<160;x++) {
                    int src=(y*160+x)*4,dst=((i/8*160+y)*1280+i%8*160+x)*4;
                    pixels[dst]=rgba[src+2];pixels[dst+1]=rgba[src+1];pixels[dst+2]=rgba[src];pixels[dst+3]=rgba[src+3];
                }
            }
            var dds=new byte[128+pixels.Length];
            void U(int offset,uint value)=>BitConverter.GetBytes(value).CopyTo(dds,offset);
            U(0,0x20534444);U(4,124);U(8,0x100f);U(12,(uint)height);U(16,1280);U(20,5120);U(28,1);U(76,32);U(80,0x41);U(88,32);U(92,0xff0000);U(96,0xff00);U(100,0xff);U(104,0xff000000);U(108,0x1000);pixels.CopyTo(dds,128);
            tpf.Textures.Add(new TPF.Texture(Atlas,9,0,dds,TPF.TPFPlatform.PC){Mipmaps=1});
            var xmlOut=new XElement("TextureAtlas",new XAttribute("imagePath",Atlas+".png"));
            for(int i=0;i<ArtCount;i++)xmlOut.Add(new XElement("SubTexture",new XAttribute("name",$"MENU_ItemIcon_{Icon(i)}.png"),new XAttribute("x",i%8*160),new XAttribute("y",i/8*160),new XAttribute("width",160),new XAttribute("height",160),new XAttribute("half",0)));
            var template=layout.Files.First(f=>f.Name.EndsWith(".layout"));
            var name=template.Name[..(template.Name.LastIndexOf('\\')+1)]+Atlas+".layout";
            layout.Files.Add(new BinderFile(template.Flags,layout.Files.Max(f=>f.ID)+1,name,Encoding.UTF8.GetBytes(xmlOut.ToString())){CompressionInfo=template.CompressionInfo});
            var dest=Path.Combine(output,"menu",quality);Directory.CreateDirectory(dest);
            tpf.Write(Path.Combine(dest,"01_common.tpf.dcx"));layout.Write(Path.Combine(dest,"01_common.sblytbnd.dcx"));
            var check=TPF.Read(Path.Combine(dest,"01_common.tpf.dcx"));var checkLayout=BND4.Read(Path.Combine(dest,"01_common.sblytbnd.dcx"));
            foreach(var t in originalTextures)if(!check.Textures.Single(x=>x.Name==t.Name).Bytes.SequenceEqual(t.Bytes))throw new Exception("Unrelated texture changed");
            foreach(var f in originalLayouts)if(!checkLayout.Files.Single(x=>x.ID==f.ID).Bytes.SequenceEqual(f.Bytes))throw new Exception("Unrelated layout changed");
            if(!check.Textures.Single(t=>t.Name==Atlas).Bytes.SequenceEqual(dds))throw new Exception("Ember atlas roundtrip failed");
            var checkedXml=XElement.Parse(Encoding.UTF8.GetString(checkLayout.Files.Single(f=>f.Name.EndsWith(Atlas+".layout")).Bytes));
            if(!XNode.DeepEquals(checkedXml,xmlOut))throw new Exception("Ember icon layout roundtrip failed");
            Console.WriteLine($"{quality}: {ArtCount} native icons verified, existing resources preserved");
        }
        if(iconsOnly){SyncLocalized(input,output,output);return;}
        var msgPath="msg/zhocn/item_dlc02.msgbnd.dcx";var msg=BND4.Read(Path.Combine(input,msgPath));
        foreach(var f in msg.Files.Where(f=>Path.GetFileNameWithoutExtension(f.Name).Split("_dlc")[0]=="GoodsName")) {
            var fmg=FMG.Read(f.Bytes);
            for(int i=0;i<keys.Length;i++){
                int id=GoodsBase+Index(i);string name="余烬："+names[keys[i]];
                var entry=fmg.Entries.SingleOrDefault(e=>e.ID==id);
                bool previousName=id==9900015&&keys[i]=="SpiritCommand"&&entry?.Text=="余烬：灵唤铃的号令";
                if(entry!=null&&entry.Text!=name&&!previousName)throw new Exception($"FMG ID collision: {id}");
                fmg[id]=name;
            }
            f.Bytes=fmg.Write();
        }
        var tables=ItemTextTables.Read(msg);
        for(int i=0;i<keys.Length;i++)if(tables["GoodsName"].Entries.Single(e=>e.ID==GoodsBase+Index(i)).Text!="余烬："+names[keys[i]])throw new Exception("Ember name missing");
        Directory.CreateDirectory(Path.GetDirectoryName(Path.Combine(output,msgPath))!);msg.Write(Path.Combine(output,msgPath));
        Console.WriteLine($"{keys.Length} display-only goods and names generated; no inventory grant configured");
        SyncLocalized(input,output,output);
        WriteItemText(input,output);
    }

    public static void WriteItemText(string input,string output) {
        var start=new System.Diagnostics.ProcessStartInfo("cargo","run --quiet --example ember_item_text"){
            RedirectStandardOutput=true,UseShellExecute=false,StandardOutputEncoding=Encoding.UTF8
        };
        using var exporter=System.Diagnostics.Process.Start(start)??throw new Exception("Unable to start ember text export");
        var json=exporter.StandardOutput.ReadToEnd();exporter.WaitForExit();
        if(exporter.ExitCode!=0)throw new Exception("Ember text export failed");
        var rows=System.Text.Json.JsonSerializer.Deserialize<Dictionary<int,string[]>>(json)!;
        foreach(var (lang,index) in new[]{("zhocn",0),("zhotw",1),("engus",2)}){
            var relative=Path.Combine("msg",lang,"item_dlc02.msgbnd.dcx");var dest=Path.Combine(output,relative);
            var binder=BND4.Read(File.Exists(dest)?dest:Path.Combine(input,relative));
            foreach(var file in binder.Files.Where(f=>Path.GetFileNameWithoutExtension(f.Name).Split("_dlc")[0]=="GoodsName")){
                var table=FMG.Read(file.Bytes);
                foreach(var (id,labels) in rows){
                    var old=table[id];
                    if(string.IsNullOrWhiteSpace(old)||id==9900015&&old is "餘燼：靈喚鈴的號令" or "Embers: Spiritcaller's Command")
                        table[id]=labels[3+index];
                }
                table.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));file.Bytes=table.Write();
            }
            var files=binder.Files.Where(f=>Path.GetFileNameWithoutExtension(f.Name).Split("_dlc")[0] is "GoodsInfo" or "GoodsCaption").ToArray();
            if(files.Length!=6)throw new Exception($"Missing ember text tables: {lang}");
            foreach(var file in files){
                var table=FMG.Read(file.Bytes);
                foreach(var (id,labels) in rows){
                    var value=labels[index];
                    if(string.IsNullOrWhiteSpace(value)||index==2&&Regex.IsMatch(value,@"[\u3400-\u9fff]"))throw new Exception($"Missing {lang} translation for {id}: {value}");
                    table[id]=value;
                }
                table.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));file.Bytes=table.Write();
            }
            Directory.CreateDirectory(Path.GetDirectoryName(dest)!);binder.Write(dest);
            foreach(var file in BND4.Read(dest).Files.Where(f=>files.Any(old=>old.ID==f.ID))){
                var table=FMG.Read(file.Bytes);
                if(rows.Any(pair=>table[pair.Key]!=pair.Value[index]))throw new Exception($"Ember text roundtrip failed: {lang}/{file.ID}");
            }
            Console.WriteLine($"{lang}: verified {rows.Count} ember descriptions");
        }
    }

    public static void SyncLocalized(string input,string output,string? atlasSource=null) {
        var locales=Path.Combine(input,"locales");if(!Directory.Exists(locales))return;
        foreach(var locale in Directory.GetDirectories(locales))foreach(var quality in new[]{"hi","low"}) {
            var relative=Path.Combine("locales",Path.GetFileName(locale),"menu",quality);
            var dir=Path.Combine(input,relative);if(!Directory.Exists(dir))continue;
            var shared=Path.Combine(atlasSource??input,"menu",quality);
            var sourceTexture=TPF.Read(Path.Combine(shared,"01_common.tpf.dcx")).Textures.Single(t=>t.Name==Atlas);
            var sourceLayout=BND4.Read(Path.Combine(shared,"01_common.sblytbnd.dcx")).Files.Single(f=>f.Name.EndsWith(Atlas+".layout"));
            var xml=XElement.Parse(Encoding.UTF8.GetString(sourceLayout.Bytes));
            foreach(var id in Enumerable.Range(0,87).Select(Icon))
                if(!xml.Elements().Any(e=>(string?)e.Attribute("name")==$"MENU_ItemIcon_{id}.png"))throw new Exception("Missing new ember icon: "+id);
            var tpf=TPF.Read(Path.Combine(dir,"01_common.tpf.dcx"));var layout=BND4.Read(Path.Combine(dir,"01_common.sblytbnd.dcx"));
            var oldTextures=tpf.Textures.Where(t=>t.Name!=Atlas).ToArray();
            var oldLayouts=layout.Files.Where(f=>!f.Name.EndsWith(Atlas+".layout")).ToArray();
            tpf.Textures.RemoveAll(t=>t.Name==Atlas);tpf.Textures.Add(sourceTexture);
            var existing=layout.Files.SingleOrDefault(f=>f.Name.EndsWith(Atlas+".layout"));
            if(existing!=null)existing.Bytes=sourceLayout.Bytes;
            else layout.Files.Add(new BinderFile(sourceLayout.Flags,layout.Files.Max(f=>f.ID)+1,sourceLayout.Name,sourceLayout.Bytes){CompressionInfo=sourceLayout.CompressionInfo});
            var dest=Path.Combine(output,relative);Directory.CreateDirectory(dest);
            var texturePath=Path.Combine(dest,"01_common.tpf.dcx");var layoutPath=Path.Combine(dest,"01_common.sblytbnd.dcx");
            tpf.Write(texturePath);layout.Write(layoutPath);
            var check=TPF.Read(texturePath);var checkLayout=BND4.Read(layoutPath);
            if(!check.Textures.Single(t=>t.Name==Atlas).Bytes.SequenceEqual(sourceTexture.Bytes)||
                !checkLayout.Files.Single(f=>f.Name.EndsWith(Atlas+".layout")).Bytes.SequenceEqual(sourceLayout.Bytes))throw new Exception("Localized ember icons differ");
            foreach(var t in oldTextures)if(!check.Textures.Single(x=>x.Name==t.Name).Bytes.SequenceEqual(t.Bytes))throw new Exception("Unrelated localized texture changed");
            foreach(var f in oldLayouts)if(!checkLayout.Files.Single(x=>x.ID==f.ID).Bytes.SequenceEqual(f.Bytes))throw new Exception("Unrelated localized layout changed");
            Console.WriteLine($"{relative}: synchronized ember icons; localized content preserved");
        }
    }
}
