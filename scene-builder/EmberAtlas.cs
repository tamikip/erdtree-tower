using System.Xml.Linq;
using SoulsFormats;

static class EmberAtlas {
    public const int ArtCount=87, GoodsBase=9900000;
    public const string Atlas="SB_Icon_TowerEmbers";
    // Slot 36 is retired. IDs 65070–65080 belong to TowerRelics.
    public static int Icon(int index)=>65000+index+(index>=70?11:0);
    public static (TPF.Texture Texture,XElement Layout) Create(string input) =>
        Create(input,Atlas,Enumerable.Range(990000,ArtCount).ToArray(),Icon);

    public static (TPF.Texture Texture,XElement Layout) Create(string input,string name,int[] art,Func<int,int> icon) {
        int height=((art.Length+7)/8)*160;
        var pixels=new byte[1280*height*4];
        for(int i=0;i<art.Length;i++) {
            var rgba=File.ReadAllBytes(Path.Combine(input,"reward-icons",$"{art[i]}.rgba"));
            if(rgba.Length!=102400)throw new InvalidDataException($"Invalid artwork {art[i]}");
            for(int y=0;y<160;y++)for(int x=0;x<160;x++) {
                int src=(y*160+x)*4,dst=((i/8*160+y)*1280+i%8*160+x)*4;
                pixels[dst]=rgba[src+2];pixels[dst+1]=rgba[src+1];pixels[dst+2]=rgba[src];pixels[dst+3]=rgba[src+3];
            }
        }
        var dds=new byte[128+pixels.Length];
        void U(int offset,uint value)=>BitConverter.GetBytes(value).CopyTo(dds,offset);
        U(0,0x20534444);U(4,124);U(8,0x100f);U(12,(uint)height);U(16,1280);U(20,5120);U(28,1);U(76,32);U(80,0x41);U(88,32);U(92,0xff0000);U(96,0xff00);U(100,0xff);U(104,0xff000000);U(108,0x1000);pixels.CopyTo(dds,128);
        var texture=new TPF.Texture(name,9,0,dds,TPF.TPFPlatform.PC){Mipmaps=1};
        var xmlOut=new XElement("TextureAtlas",new XAttribute("imagePath",name+".png"));
        for(int i=0;i<art.Length;i++)xmlOut.Add(new XElement("SubTexture",new XAttribute("name",$"MENU_ItemIcon_{icon(i)}.png"),new XAttribute("x",i%8*160),new XAttribute("y",i/8*160),new XAttribute("width",160),new XAttribute("height",160),new XAttribute("half",0)));
        return (texture,xmlOut);
    }
}
