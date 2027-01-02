using SoulsFormats;
using SoulsFormats.Cryptography;
using System.Text;
using System.Xml.Linq;
using static EmberAtlas;

static class ProfileIcons {
    const string Relics="SB_Icon_TowerRelics";
    const string Rewards="SB_Icon_ERTE_Rewards";
    const int RewardBase=64990;
    static readonly int[] Charms={2035,2125,8260,8270};

    internal static bool IsItemPage(string page) => page!=null && (
        page.StartsWith("SB_Icon_Ext_") || page.StartsWith("SB_Icon_Combined_") ||
        page.StartsWith("SB_Icon_Tower") || page.StartsWith("SB_Icon_Terra") ||
        page.StartsWith("SB_Icon_Starblade") || page.StartsWith("SB_SHS_SB_Icon_") ||
        page=="SB_Icon_ERTE_Supplies" || page==Rewards);

    public static void Apply(string root,string defs,bool repair) {
        var art=Create(root);
        // ERTE's original weapon and charm icons overlap tower spell and weapon quality pages.
        var rewardIds=Charms.Select(id=>0x20000000+id).Prepend(180000).ToArray();
        var icons=File.ReadLines(Path.Combine(root,"reward-details.tsv")).Select(s=>s.Split('\t',3))
            .Where(s=>s.Length>1 && int.TryParse(s[0],out int id) && rewardIds.Contains(id))
            .ToDictionary(s=>int.Parse(s[0]),s=>int.Parse(s[1]));
        var rewards=Create(root,Rewards,rewardIds.Select(id=>icons[id]).ToArray(),i=>RewardBase+i);
        var rarities=Parameters(root,defs,repair);
        (List<(TPF.Texture Texture,XElement Layout)> Pages,string[] Rows)? spells=null;
        foreach(var mode in new[]{"hi","low"}) {
            var shared=new Menu(Path.Combine(root,"menu",mode));
            var en=Path.Combine(root,"locales","en-US","menu",mode);
            var english=File.Exists(Path.Combine(en,"01_common.sblytbnd.dcx")) ? new Menu(en) : null;
            if(!shared.Pages.ContainsKey(Relics) && english!=null)shared.Copy(english,Relics);
            shared.Set(art.Texture,new XElement(art.Layout));
            shared.Set(rewards.Texture,new XElement(rewards.Layout),shared.Pages[Atlas].file);
            spells??=SpellIcons.Build(root,id=>rarities.TryGetValue(id,out int tier)?tier:null,shared.Bc7Header());
            foreach(var (texture,layout) in spells.Value.Pages)shared.Set(texture,new XElement(layout),shared.Pages[Atlas].file);
            shared.Details();
            if(english!=null) {
                foreach(var name in shared.Pages.Keys.Where(IsItemPage))
                    english.Copy(shared,name);
            }
            shared.Validate();
            english?.Validate();
            shared.Save(repair);
            english?.Save(repair);
        }
        var table=Path.Combine(root,SpellIcons.Table);
        if(!File.Exists(table) || !File.ReadLines(table).SequenceEqual(spells.Value.Rows)) {
            if(!repair)throw new InvalidDataException("Stale "+SpellIcons.Table);
            ProfileAssets.Replace(table,tmp=>File.WriteAllLines(tmp,spells.Value.Rows));
        }
        Console.WriteLine($"Framed {spells.Value.Rows.Length} imported spells on {spells.Value.Pages.Count} pages");
    }

    /// 返回每件道具的稀有度，导入法术的品质底按它选
    static Dictionary<int,int> Parameters(string root,string defs,bool repair) {
        var path=Path.Combine(root,"regulation.bin");
        var reg=RegulationDecryptor.DecryptERRegulation(path);
        var changed=new List<BinderFile>();
        int changes=0;
        var rarities=new Dictionary<int,int>();

        void Update(string name,Action<Dictionary<int,PARAM.Row>> apply) {
            var file=reg.Files.Single(f=>Path.GetFileNameWithoutExtension(f.Name)==name);
            var param=PARAM.Read(file.Bytes);
            param.ApplyParamdef(PARAMDEF.XmlDeserialize(Path.Combine(defs,name+".xml")));
            int before=changes;
            apply(param.Rows.Where(r=>r.ID>=0).ToDictionary(r=>r.ID));
            if(changes==before)return;
            file.Bytes=param.Write();
            changed.Add(file);
        }

        void Set(PARAM.Row row,int id,int? old=null) {
            var cell=row["iconId"];
            int current=Convert.ToInt32(cell.Value);
            if(current==id)return;
            if(old!=null && current!=old)
                throw new InvalidDataException($"Conflicting item icon {current} for {row.ID}");
            if(!repair)throw new InvalidDataException($"Stale item icon for {row.ID}: {current}, expected {id}");
            cell.Value=checked((ushort)id);
            changes++;
        }

        Update("EquipParamGoods",rows=>{
            foreach(var (id,row) in rows)rarities[id]=Convert.ToInt32(row["rarity"].Value);
            for(int i=0;i<ArtCount;i++) {
                if(i==36)continue;
                int id=GoodsBase+i;
                if(!rows.TryGetValue(id,out var display) || !rows.TryGetValue(id&0x7fffff,out var receipt) ||
                   !(display.Name?.StartsWith("Tower ember display ")==true && receipt.Name=="Shop receipt "+display.Name ||
                     i is >=51 and <=59 && display.Name==$"Tower deadeye ember display {i}" && receipt.Name==$"Tower deadeye ember shop receipt {i}"))
                    throw new InvalidDataException($"Missing or conflicting ember goods: {id}");
                Set(display,EmberAtlas.Icon(i));
                Set(receipt,EmberAtlas.Icon(i));
            }
            if(rows.TryGetValue(1800,out var item) && item.Name?.Contains("Rotten Crystal Throwing Chakram")==true)
                Set(item,RewardBase,46004);
        });
        Update("EquipParamAccessory",rows=>{
            for(int i=0;i<Charms.Length;i++)Set(rows[Charms[i]],RewardBase+1+i,50000+i);
        });
        Update("EquipParamWeapon",rows=>{
            Set(rows[180000],RewardBase,46004);
            foreach(var line in File.ReadLines(Path.Combine(root,"affix-v2-catalog.txt"))) {
                if(!line.StartsWith("weapon|"))continue;
                var fields=line.Split('|');
                if(fields[2]=="180000")Set(rows[int.Parse(fields[1])],RewardBase,46004);
            }
        });
        if(changes==0)return rarities;
        ProfileAssets.Replace(path,tmp=>{
            RegulationDecryptor.EncryptERRegulation(tmp,reg);
            var check=RegulationDecryptor.DecryptERRegulation(tmp);
            foreach(var file in changed)
                if(!check.Files.Single(f=>f.Name==file.Name).Bytes.AsSpan().SequenceEqual(file.Bytes))
                    throw new IOException($"Icon parameter readback failed: {file.Name}");
        });
        Console.WriteLine($"Updated {changes} item and receipt icons");
        return rarities;
    }

    sealed class Menu {
        readonly string dir,layoutPath,texturePath;
        readonly BND4 layout;
        readonly TPF textures;
        readonly Dictionary<int,byte[]> before;
        readonly Dictionary<string,TPF.Texture> images;
        internal readonly Dictionary<string,(BinderFile file,XElement xml)> Pages=new(StringComparer.OrdinalIgnoreCase);
        bool changed;
        internal Menu(string folder) {
            dir=folder;
            layoutPath=Path.Combine(folder,"01_common.sblytbnd.dcx");
            texturePath=Path.Combine(folder,"01_common.tpf.dcx");
            layout=BND4.Read(layoutPath);
            textures=TPF.Read(texturePath);
            images=textures.Textures.Where(t=>IsItemPage(t.Name)).ToDictionary(t=>t.Name,StringComparer.OrdinalIgnoreCase);
            before=layout.Files.ToDictionary(f=>f.ID,f=>f.Bytes);
            foreach(var file in layout.Files.Where(f=>f.Name.EndsWith(".layout"))) {
                var xml=XElement.Parse(Encoding.UTF8.GetString(file.Bytes).Trim('\uFEFF','\0'));
                var name=Path.GetFileNameWithoutExtension((string)xml.Attribute("imagePath"));
                if(!string.IsNullOrEmpty(name))Pages.Add(name,(file,xml));
            }
        }

        internal void Copy(Menu source,string name) {
            var (file,xml)=source.Pages[name];
            Set(source.images[name],new XElement(xml),file);
        }

        internal void Set(TPF.Texture image,XElement xml,BinderFile donor=null) {
            var name=image.Name;
            if(!Pages.TryGetValue(name,out var old)) {
                if(donor==null)throw new InvalidDataException($"Missing {name} in {dir}");
                var filename=Path.Combine(Path.GetDirectoryName(donor.Name),name+".layout");
                var added=new BinderFile(donor.Flags,layout.Files.Max(f=>f.ID)+1,filename,Encoding.UTF8.GetBytes(xml.ToString())){CompressionInfo=donor.CompressionInfo};
                layout.Files.Add(added);
                Pages.Add(name,(added,xml));
            } else if(!XNode.DeepEquals(old.xml,xml)) {
                old.file.Bytes=Encoding.UTF8.GetBytes(xml.ToString());
                Pages[name]=(old.file,xml);
            }
            if(images.TryGetValue(name,out var previous)) {
                if(previous.Format==image.Format && previous.Bytes.AsSpan().SequenceEqual(image.Bytes))return;
                textures.Textures[textures.Textures.IndexOf(previous)]=image;
            } else textures.Textures.Add(image);
            images[name]=image;
            changed=true;
        }

        /// 品质图集是 BC7，它的文件头可以直接套用到新图集
        internal byte[] Bc7Header() => images["SB_Icon_TowerWeapons_00"].Bytes[..148];

        internal void Details() {
            IconAtlas.AddDetails(dir,null,Pages.Values);
        }

        internal void Validate() {
            var names=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach(var (name,entry) in Pages) {
                var custom=IsItemPage(name);
                var bytes=custom ? images[name].Bytes : null;
                foreach(var tile in entry.xml.Elements("SubTexture")) {
                    var id=(string)tile.Attribute("name");
                    if(id==null || !(id.StartsWith("MENU_ItemIcon_") || id.StartsWith("MENU_Knowledge_")))continue;
                    if(!names.Add(id))throw new InvalidDataException($"Duplicate {id} in {dir}");
                    if(!custom || id.StartsWith("MENU_Knowledge_"))continue;
                    int x=(int)tile.Attribute("x"), y=(int)tile.Attribute("y");
                    if(x<0 || y<0 || x+(int)tile.Attribute("width")>BitConverter.ToInt32(bytes,16) ||
                       y+(int)tile.Attribute("height")>BitConverter.ToInt32(bytes,12))
                        throw new InvalidDataException($"Out of bounds: {name} {id} in {dir}");
                }
            }
            for(int i=65070;i<=65080;i++)
                if(!names.Contains($"MENU_ItemIcon_{i}.png"))throw new InvalidDataException($"Missing relic {i} in {dir}");
        }

        internal void Save(bool repair) {
            bool layoutChanged=layout.Files.Any(f=>!before.TryGetValue(f.ID,out var bytes)||!bytes.AsSpan().SequenceEqual(f.Bytes));
            if(!changed&&!layoutChanged)return;
            if(!repair)throw new InvalidDataException($"Stale menu resources in {dir} (texture={changed}, layout={string.Join(",",layout.Files.Where(f=>!before.TryGetValue(f.ID,out var bytes)||!bytes.AsSpan().SequenceEqual(f.Bytes)).Select(f=>Path.GetFileName(f.Name)))})");
            if(changed)ProfileAssets.Replace(texturePath,tmp=>{
                textures.Compression=new DCX.DcxKrakCompressionInfo(1);
                textures.Write(tmp);
                var check=TPF.Read(tmp);
                if(check.Textures.Count!=textures.Textures.Count || check.Textures.Zip(textures.Textures)
                   .Any(t=>t.First.Name!=t.Second.Name || !t.First.Bytes.AsSpan().SequenceEqual(t.Second.Bytes)))
                    throw new IOException("Icon texture readback failed");
            });
            if(layoutChanged)ProfileAssets.Replace(layoutPath,tmp=>{
                layout.Write(tmp);
                var check=BND4.Read(tmp);
                if(check.Files.Count!=layout.Files.Count || check.Files.Zip(layout.Files).Any(t=>t.First.ID!=t.Second.ID ||
                   t.First.Name!=t.Second.Name || !t.First.Bytes.AsSpan().SequenceEqual(t.Second.Bytes)))
                    throw new IOException("Icon layout readback failed");
            });
            Console.WriteLine($"Repaired item menu {dir} (texture={changed}, layout={layoutChanged})");
        }
    }
}