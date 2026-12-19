using SoulsFormats;

sealed partial class Pools
{
    static int Bar(int combo,int index,bool boss){
        if(!boss)return index<256?98000000+combo*256+index:99000000+combo*64+index-256;
        if(combo<111)return 9700000+combo*200+index;
        if(combo>=215)return 9750000+(combo-215)*256+index;
        return index<144?9722200+(combo-111)*144+index:9740000+(combo-111)*64+index-144;
    }
    void BuildMessages(){
        var existing=MelinaAssets.PreviewNames(input).Select((name,i)=>(name,i)).ToDictionary(p=>p.name,p=>p.i);
        var order=MelinaAssets.PreviewNames(output);
        var names=Read(output,"enemy-pools.txt").Select(l=>l.Split('|')[4]).Distinct().ToList();
        var combos=Read(input,"boss-affix-combos.txt").Select(l=>int.Parse(l.Split('|')[0])).ToArray();
        var added=Additions.ToDictionary(x=>x.Cn);
        Require(names.Count<=320&&combos.Length==323&&order.Length<=499,"Message range exhausted");
        foreach(string lang in new[]{"zhocn","zhotw","engus"}){
            foreach(string group in new[]{"item","menu"}){
                string file=$"msg/{lang}/{group}_dlc02.msgbnd.dcx";
                var bnd=BND4.Read(Path.Combine(input,file));
                var written=new Dictionary<(int,int),string>();
                void Edit(int section,Action<Dictionary<int,string>> replace){
                    var ent=bnd.Files.Single(f=>f.ID==section);
                    var fmg=FMG.Read(ent.Bytes);
                    var data=fmg.Entries.ToDictionary(e=>e.ID,e=>e.Text);
                    var before=new Dictionary<int,string>(data);
                    replace(data);
                    fmg.Entries.Clear();
                    foreach(var(id,text) in data.OrderBy(x=>x.Key)){
                        if(!before.TryGetValue(id,out var old)||old!=text)written.Add((section,id),text);
                        fmg.Entries.Add(new(id,text));
                    }
                    ent.Bytes=fmg.Write();
                }
                if(group=="menu"){
                    Edit(MelinaAssets.PreviewMenu,entries=>{
                        var old=new Dictionary<int,string>(entries);
                        for(int i=0;i<order.Length;i++){
                            string label=order[i];
                            for(int count=1;count<=15;count++){
                                int id=MelinaAssets.PreviewId(i,count);
                                if(added.TryGetValue(label,out var actor))entries[id]=$"{actor.Name(lang)} ×{count}";
                                else if(existing[label]!=i)entries[id]=old[MelinaAssets.PreviewId(existing[label],count)];
                            }
                        }
                    });
                }else{
                    Edit(18,entries=>{
                        foreach(var x in Additions){
                            int first=x.Boss?9600000:9610000;
                            int idx=x.Boss?x.Index:names.IndexOf(x.Cn);
                            string label=x.Name(lang),sample=entries[first];
                            Require(idx>=0&&!string.IsNullOrEmpty(sample),"Missing text template");
                            entries[first+idx]=label;
                            foreach(int combo in combos){
                                var original=entries[Bar(combo,0,x.Boss)];
                                Require(original.EndsWith(sample,StringComparison.Ordinal),"Missing prefix "+lang+"/"+combo);
                                entries[Bar(combo,idx,x.Boss)]=original[..^sample.Length]+label;
                            }
                        }
                    });
                    if(hasConv){
                        int ash=Map("EquipParamGem",80600),art=Map("SwordArtsParam",831);
                        Edit(35,e=>e[ash]=AshLabel(lang));
                        Edit(36,e=>e[ash]=AshSkill(lang));
                        Edit(37,e=>e[ash]=AshSkill(lang));
                        Edit(42,e=>e[art]=AshName(lang));
                        Edit(43,e=>e[art]=AshSkill(lang));
                    }
                }
                bnd.Write(Dest(file));
                var check=BND4.Read(Dest(file));
                foreach(var sheet in written.GroupBy(k=>k.Key.Item1)){
                    var fmg=FMG.Read(check.Files.Single(f=>f.ID==sheet.Key).Bytes).Entries.ToDictionary(e=>e.ID,e=>e.Text);
                    foreach(var change in sheet)Require(fmg[change.Key.Item2]==change.Value,"Invalid text readback "+file);
                }
            }
        }
    }
}
