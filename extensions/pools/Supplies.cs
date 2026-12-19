using SoulsFormats;
using System.Reflection;
using System.Text;
using System.Xml.Linq;
using System.Security.Cryptography;

sealed partial class Pools
{
    static Dictionary<int,string[]> Supplies(){
        using var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("Pools.supplies.tsv");
        using var reader=new StreamReader(stream!);
        return reader.ReadToEnd().Split('\n',StringSplitOptions.TrimEntries|StringSplitOptions.RemoveEmptyEntries)
            .Select(s=>s.Split('|')).ToDictionary(v=>int.Parse(v[0]));
    }

    public void BuildSupplies(string donor){
        Require(hasErte,"ERTE supplies require ERTE content");
        var list=Supplies();
        var src=new Tables(donor,defs);
        var rows=src.Get("EquipParamGoods",list.Keys.ToHashSet());
        var goods=target.Get("EquipParamGoods");
        var attacks=target.IDs("AtkParam_Pc");
        var effects=target.IDs("SpEffectParam");
        var scaling=target.IDs("AttackElementCorrectParam");
        var bullets=target.Get("Bullet");
        var ids=rows.Rows.Values.Select(r=>Number(r,"refVirtualWepId")).Where(id=>id>0).ToHashSet();
        var sourceWeapons=src.Get("EquipParamWeapon",ids);
        var weapons=target.Get("EquipParamWeapon");
        var icons=new HashSet<int>();
        var checkedBullets=new HashSet<int>();
        void Projectile(int id){
            if(id<=0||!checkedBullets.Add(id))return;
            var bullet=bullets[id];
            int hit=Number(bullet,"atkId_Bullet");
            Require(hit<=0||attacks.Contains(hit),"Missing projectile damage "+hit);
            foreach(var field in new[]{"spEffectIDForShooter","spEffectId0","spEffectId1","spEffectId2","spEffectId3","spEffectId4"}){
                int fx=Number(bullet,field);
                Require(fx<=0||effects.Contains(fx),"Missing effect "+fx);
            }
            Projectile(Number(bullet,"HitBulletID"));
            Projectile(Number(bullet,"intervalCreateBulletId"));
        }
        var offers=Read(input,"shop-extras.txt").ToList();
        foreach(var (id,v) in list){
            var original=rows[id];
            int qty=v[1]=="grease"?1:-1;
            var r=goods.Rows.GetValueOrDefault(id)??goods.Add(original,id);
            if(!goods.Dirty&&Number(r,"sellValue")>0)Require(Number(r,"sellValue")<=10,"Unexpected existing price "+id);
            foreach(var key in new[]{"goodsType","isConsume","isEquip","enable_live","enable_white","enable_multi","refCategory","refId_default","refId_1","refVirtualWepId","iconId","goodsUseAnim"})
                Require(Number(r,key)==Number(original,key),"Conflicting supply "+id);
            Require(Number(r,"goodsType")==0&&Number(r,"isConsume")==1&&Number(r,"isEquip")==1&&Number(r,"enable_multi")==1&&Number(r,"enable_live")==1&&Number(r,"enable_white")==1&&Number(r,"disable_offline")==0,"Unusable supply "+id);
            Require(icons.Add(Number(r,"iconId")),"Duplicate icon "+id);
            // Avoid buying an unlimited stack and selling it at the original mod's higher price.
            if(Number(r,"sellValue")>0)Set(r,"sellValue",10);
            if(v[1]=="grease"){
                Require(Number(r,"refCategory")==2&&effects.Contains(Number(r,"refId_default"))&&effects.Contains(Number(r,"refId_1")),"Missing grease effect "+id);
            }else{
                int w=Number(r,"refVirtualWepId");
                Require(Number(r,"refCategory")==1&&Number(r,"refId_default")>0&&w>0,"Invalid projectile "+id);
                var weapon=weapons.Rows.GetValueOrDefault(w)??weapons.Add(sourceWeapons[w],w);
                int correct=Number(weapon,"attackElementCorrectId");
                Require(correct==Number(sourceWeapons[w],"attackElementCorrectId")&&scaling.Contains(correct),"Missing damage scaling "+id);
                Projectile(Number(r,"refId_default"));
            }
            string offer=$"{v[1]}|3|{id}|{v[2]}|{qty}|{v[3]}";
            var existing=offers.SingleOrDefault(l=>l.Split('|') is [_, "3",var key,..]&&int.Parse(key)==id);
            if(existing==null)offers.Add(offer);else Require(existing==offer,"Conflicting stock "+id);
        }
        Write("shop-extras.txt",offers);
        SupplyIcons(donor,icons);
        SupplyText(list);
        target.Save(Dest("regulation.bin"));
        var check=new Tables(output,defs);
        var restored=check.Get("EquipParamGoods",list.Keys.ToHashSet());
        Require(ids.IsSubsetOf(check.IDs("EquipParamWeapon")),"Missing virtual weapon");
        foreach(int id in list.Keys)Require(Number(restored[id],"sellValue")<=10&&Number(restored[id],"refId_default")==Number(rows[id],"refId_default"),"Bad supply readback "+id);
        Console.WriteLine($"{pack}: {list.Count} supplies, {ids.Count} virtual weapons, {checkedBullets.Count} projectiles, {icons.Count} icons, 3 languages verified");
    }

    void SupplyIcons(string donor,HashSet<int> icons){
        static XElement Xml(BinderFile f)=>XElement.Parse(Encoding.UTF8.GetString(f.Bytes).Trim('\uFEFF','\0'));
        static string Name(int id)=>$"MENU_ItemIcon_{id:D5}.png";
        const string anchor="MENU_ItemIcon_46004.png";
        static bool HasAnchor(BinderFile f)=>f.Name.EndsWith(".layout")&&Xml(f).Elements().Any(e=>(string)e.Attribute("name")==anchor);
        var src=Xml(BND4.Read(Path.Combine(donor,"menu/hi/01_common.sblytbnd.dcx")).Files.Single(HasAnchor));
        foreach(string res in new[]{"hi","low"}){
            string rel=$"menu/{res}/01_common.sblytbnd.dcx";
            var binder=BND4.Read(Path.Combine(input,rel));
            var entry=binder.Files.Single(HasAnchor);
            var sheet=Xml(entry);
            string atlas=Path.GetFileNameWithoutExtension((string)sheet.Attribute("imagePath"));
            var texture=TPF.Read(Path.Combine(input,$"menu/{res}/01_common.tpf.dcx")).Textures.Single(t=>t.Name.Equals(atlas,StringComparison.OrdinalIgnoreCase));
            Require(Convert.ToHexString(SHA256.HashData(texture.Bytes))=="AA27BDC853F261A6729E1FAFF5153AA646F8B7630B0F960E9F4974B3C4F19B36","Unsupported ERTE icon atlas");
            var taken=binder.Files.Where(f=>f.Name.EndsWith(".layout")).SelectMany(f=>Xml(f).Elements()).Select(e=>(string)e.Attribute("name")).ToHashSet();
            foreach(int icon in icons){
                var label=Name(icon);
                var node=src.Elements().Single(e=>(string)e.Attribute("name")==label);
                if(taken.Contains(label))Require(sheet.Elements().Any(e=>XNode.DeepEquals(e,node)),"Icon conflict "+label);
                else sheet.Add(new XElement(node));
            }
            entry.Bytes=Encoding.UTF8.GetBytes(sheet.ToString());
            binder.Write(Dest(rel));
            var result=Xml(BND4.Read(Dest(rel)).Files.Single(HasAnchor));
            foreach(int id in icons)Require(result.Elements().Count(e=>(string)e.Attribute("name")==Name(id))==1,"Missing icon "+id);
        }
    }

    void SupplyText(Dictionary<int,string[]> list){
        foreach(var (lang,col) in new[]{("zhocn",3),("zhotw",4),("engus",5)}){
            string rel=$"msg/{lang}/item_dlc02.msgbnd.dcx";
            var binder=BND4.Read(Path.Combine(input,rel));
            foreach(int section in new[]{10,20,24}){
                var file=binder.Files.Single(f=>f.ID==section);
                var fmg=FMG.Read(file.Bytes);
                foreach(var (id,v) in list){
                    string label=v[section==10?col:col+3];
                    var prev=fmg.Entries.SingleOrDefault(e=>e.ID==id);
                    Require(string.IsNullOrWhiteSpace(prev?.Text)||prev.Text==label,"Text collision "+lang+"/"+section+"/"+id);
                    if(prev==null)fmg.Entries.Add(new(id,label));else prev.Text=label;
                }
                fmg.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));
                file.Bytes=fmg.Write();
            }
            binder.Write(Dest(rel));
            var result=BND4.Read(Dest(rel));
            foreach(int section in new[]{10,20,24}){
                var fmg=FMG.Read(result.Files.Single(f=>f.ID==section).Bytes);
                foreach(var (id,v) in list)Require(fmg.Entries.Single(e=>e.ID==id).Text==v[section==10?col:col+3],"Missing supply text "+id);
            }
        }
    }
}
