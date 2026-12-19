using SoulsFormats;
using System.Numerics;

static class ChallengeSwitch
{
    const string Map="map/mapstudio/m13_00_00_00.msb.dcx",Events="event/m13_00_00_00.emevd.dcx";
    const uint Anchor=45021951,Rune=45021952,Active=45007990,Visible=45007893,Armed=45007894,Pressed=45007895;
    const int Action=9500004,Text=9500199;
    static void Require(bool ok,string why){if(!ok)throw new InvalidDataException(why);}
    static void Wait(EMEVD.Event e,uint flag,bool on,sbyte group=0)=>
        e.Instructions.Add(new(3,0,new object[]{group,(byte)(on?1:0),(byte)0,flag}));
    static void Set(EMEVD.Event e,uint flag,bool on)=>
        e.Instructions.Add(new(2003,66,new object[]{(byte)0,flag,(byte)(on?1:0)}));
    static void Show(EMEVD.Event e,uint part,bool on)=>
        e.Instructions.Add(new(2005,3,new object[]{part,(byte)(on?1:0)}));
    static void AwaitEither(EMEVD.Event e)=>e.Instructions.Add(new(0,0,new object[]{(sbyte)0,(byte)1,(sbyte)-1}));
    static void Restart(EMEVD.Event e)=>e.Instructions.Add(new(1000,4,new object[]{(byte)1}));
    static EMEVD.Event New(uint id){
        var e=new EMEVD.Event(id,EMEVD.Event.RestBehaviorType.Restart);
        PersonalEvents.Local(e);
        return e;
    }
    static EMEVD.Event Visual(){
        var e=New(45027950);
        e.Instructions.Add(new(2006,1,new object[]{45022960u,(byte)0}));
        e.Instructions.Add(new(2006,5,new object[]{Rune,1}));
        Show(e,Rune,false);
        Wait(e,Active,true);Wait(e,Visible,true);
        Show(e,Rune,true);
        // Same native rune and dummy as the arena's portal, on an independent carrier.
        e.Instructions.Add(new(2006,4,new object[]{Rune,100,806932}));
        Wait(e,Visible,false,-1);Wait(e,Active,false,-1);AwaitEither(e);
        Restart(e);
        return e;
    }
    static EMEVD.Event Button(){
        var e=New(45027951);
        Show(e,Anchor,false);Set(e,Pressed,false);
        Wait(e,Active,true);Wait(e,Armed,true);
        Show(e,Anchor,true);
        e.Instructions.Add(new(3,24,new object[]{(sbyte)-1,Action,Anchor}));
        Wait(e,Armed,false,-1);Wait(e,Active,false,-1);AwaitEither(e);
        // Cancellation or unloading must never count as a press.
        Wait(e,Armed,true,1);Wait(e,Active,true,1);
        e.Instructions.Add(new(1000,1,new object[]{(byte)1,(byte)0,(sbyte)1}));
        Set(e,Pressed,true);
        Show(e,Anchor,false);
        Wait(e,Armed,false);Restart(e);
        return e;
    }
    static bool Same(EMEVD.Event a,EMEVD.Event b)=>a.RestBehavior==b.RestBehavior&&a.Instructions.Count==b.Instructions.Count&&
        a.Instructions.Zip(b.Instructions).All(p=>p.First.Bank==p.Second.Bank&&p.First.ID==p.Second.ID&&p.First.ArgData.SequenceEqual(p.Second.ArgData));
    public static void Build(string input,string defs,string output){
        Require(!Path.GetFullPath(input).Equals(Path.GetFullPath(output),StringComparison.OrdinalIgnoreCase),"Use a separate stage");
        string Src(string rel)=>Path.Combine(input,rel);
        string Dest(string rel){
            var path=Path.Combine(output,rel);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            return path;
        }
        var map=MSBE.Read(Src(Map));
        var events=EMEVD.Read(Src(Events));
        var initial=events.Events.Single(e=>e.ID==0);
        var beforeMap=map.Write();
        var beforeEvents=events.Write();
        var original=new Dictionary<long,EMEVD.Event>();
        var portal=map.Parts.Assets.Single(p=>p.EntityID==45021900);
        var ready=map.Parts.Assets.Any(p=>p.EntityID==Anchor&&p.Name=="tower_start_button");
        foreach(var (source,id,name) in new[]{(45021900u,Anchor,"tower_start_button"),(45024002u,Rune,"tower_start_rune")}){
            var donor=map.Parts.Assets.Single(p=>p.EntityID==source);
            Require(donor.ModelName==(id==Anchor?"AEG099_001":"AEG099_991"),"Unexpected carrier");
            if(ready)continue;
            Require(!map.Parts.GetEntries().Any(p=>p.EntityID==id)&&!map.Regions.GetEntries().Any(p=>p.EntityID==id),"Occupied switch ID");
            var part=(MSBE.Part.Asset)donor.DeepCopy();
            part.EntityID=id;part.Name=name;
            part.InstanceID=map.Parts.Assets.Where(a=>a.ModelName==part.ModelName).Max(a=>a.InstanceID)+1;
            part.EntityGroupIDs=new uint[8];part.UnkPartNames=new string[6];part.UnkT54PartName=null;
            map.Parts.Assets.Add(part);
            initial.Instructions.Insert(0,new(2005,3,new object[]{id,(byte)0}));
        }
        var replacements=new[]{Visual(),Button()};
        foreach(var next in replacements){
            var old=events.Events.Single(e=>e.ID==next.ID);
            PersonalEvents.Verify(old);
            Require(initial.Instructions.Count(i=>i.Bank==2000&&i.ID==0&&BitConverter.ToUInt32(i.ArgData,4)==next.ID)==1,"Switch event binding");
            if(ready){Require(Same(old,next),"Modified challenge event");continue;}
            if(next.ID==45027951)Require(old.Instructions.Count==8&&old.Instructions.Any(i=>i.Bank==3&&i.ID==2&&BitConverter.ToUInt32(i.ArgData,8)==45022950),"Unknown arena trigger");
            else Require(old.Instructions.Count==3&&old.Instructions[1].Bank==2006&&old.Instructions[1].ID==1,"Unknown arena visual");
            original.Add(old.ID,old);
            events.Events[events.Events.IndexOf(old)]=next;
        }
        map.Write(Dest(Map));events.Write(Dest(Events));
        var check=MSBE.Read(Dest(Map));
        var script=EMEVD.Read(Dest(Events));
        foreach(var next in replacements){
            var e=script.Events.Single(ev=>ev.ID==next.ID);
            PersonalEvents.Verify(e);
            Require(Same(e,next),"Incorrect switch event "+next.ID);
            if(!ready)script.Events[script.Events.IndexOf(e)]=original[e.ID];
        }
        foreach(uint id in new[]{Anchor,Rune}){
            var part=check.Parts.Assets.Single(p=>p.EntityID==id);
            var at=portal.Position+new Vector3(0,id==Anchor?0:1.15f,0);
            Require(Vector3.Distance(part.Position,at)<0.01f&&part.ModelName==(id==Anchor?"AEG099_001":"AEG099_991"),"Switch position");
            Require(check.Parts.Assets.Count(a=>a.ModelName==part.ModelName&&a.InstanceID==part.InstanceID)==1,"Duplicate switch instance");
            if(!ready)check.Parts.Assets.Remove(part);
        }
        if(!ready)script.Events.Single(e=>e.ID==0).Instructions.RemoveRange(0,2);
        Require(check.Write().SequenceEqual(beforeMap)&&script.Write().SequenceEqual(beforeEvents),"Unrelated arena content changed");
        var target=new Tables(input,defs);
        var buttons=target.Get("ActionButtonParam");
        var action=buttons.Rows.GetValueOrDefault(Action)??buttons.Add(buttons[9500000],Action,"Tower challenge switch");
        if(buttons.Dirty)action["textId"].Value=Text;
        Require(Convert.ToInt32(action["textId"].Value)==Text&&Convert.ToSingle(action["radius"].Value)==3f&&Convert.ToInt32(action["dummyPoly1"].Value)==194,"Wrong interaction range or prompt");
        target.Save(Dest("regulation.bin"));
        foreach(var (lang,label) in new[]{("zhocn","开启挑战"),("zhotw","開啟挑戰"),("engus","Start Challenge")}){
            string path=$"msg/{lang}/menu_dlc02.msgbnd.dcx";
            var bnd=BND4.Read(Src(path));
            var file=bnd.Files.Single(f=>f.ID==32);
            var fmg=FMG.Read(file.Bytes);
            var prior=fmg.Entries.SingleOrDefault(e=>e.ID==Text);
            if(prior==null)fmg.Entries.Add(new(Text,label));else Require(prior.Text==label,"Action text conflict");
            fmg.Entries.Sort((a,b)=>a.ID.CompareTo(b.ID));
            file.Bytes=fmg.Write();bnd.Write(Dest(path));
            var sheet=FMG.Read(BND4.Read(Dest(path)).Files.Single(f=>f.ID==32).Bytes);
            Require(sheet.Entries.Single(e=>e.ID==Text).Text==label,"Action text readback");
        }
        MusicAssets.RefreshArenaManifest(input,output);
        Console.WriteLine($"Challenge switch at {portal.Position}, action {Action}, three languages; unrelated arena data unchanged.");
    }
}
