// 击杀演出的着色器（wipeout_gpu.rs 在运行时编译，前面接上 hudhook 的 hdr.hlsl）。
// 中间全按普通画面算：抓图时把 HDR 压回普通颜色，最后输出时再换回画面的信号。
// 遮罩：mask.r = 角色，mask.g = 敌人；光晕 glow 是它们缩小后模糊的结果。
cbuffer Look:register(b0) {
    float signal,seed,aspect,card;
    float tear,smear,mono,flash;
    float zoom,center_x,center_y,horizon;
    float text_h,outline,dark,solid;
    float4 waves;
    float ring,ring_alpha,ring_warm,dusk;
    float4 burst;
    float ground,masked,fade,height;
};
Texture2D<float4> t0:register(t0);
Texture2D<float4> t1:register(t1);
Texture2D<float4> t2:register(t2);
Texture2D<float4> t3:register(t3);
SamplerState smp:register(s0);

struct Vary {float4 pos:SV_Position;float2 uv:TEXCOORD0;nointerpolation float4 stat:TEXCOORD1;};
float2 corner(uint id) {return float2(id==1?2.0:0.0,id==2?2.0:0.0);}
float4 place(float2 uv) {return float4(uv.x*2.0-1.0,1.0-uv.y*2.0,0.0,1.0);}
float luma(float3 c) {return dot(c,float3(0.299,0.587,0.114));}

// ───── 抓图：把游戏画面缩到工作尺寸 ─────
Vary vs_plain(uint id:SV_VertexID) {
    Vary o;o.uv=corner(id);o.pos=place(o.uv);o.stat=float4(0,0,0,0);return o;
}
float4 ps_copy(Vary i):SV_Target {return float4(signal_to_plain(signal_in(t0.SampleLevel(smp,i.uv,0).rgb,signal),signal),1.0);}
float3 finish(float3 c) {return signal_out(plain_to_signal(saturate(c),signal),signal);}

// ───── 遮罩：t0 正常，t1 染色标记（敌人红、角色蓝），t2 隐藏两人 ─────
// solid = 1：t1、t2 只画了人物，没有场景与特效；0：开关没找到，场景还在画面里
float3 bare(float2 uv) {return solid>0.5?t2.SampleLevel(smp,uv,0).rgb:t0.SampleLevel(smp,uv,0).rgb;}
// 有多蓝、多红。人自己发光，只剩一种颜色；被光晕照到的天空和地面还留着原来的颜色，不算
float2 marked(float2 uv) {
    float3 a=bare(uv);float3 b=t1.SampleLevel(smp,uv,0).rgb;
    float2 rest=float2(max(b.r,b.g),max(b.g,b.b));float2 main=b.br;
    float2 before=max(a.br-float2(max(a.r,a.g),max(a.g,a.b)),0.0);
    return max(main-rest-before,0.0)*smoothstep(solid>0.5?0.75:0.95,solid>0.5?0.50:0.75,rest/max(main,0.02));
}
// 顶点着色器里在整张图上取样，找出标记最强有多强（随场景曝光变化），再给阈值找位置：
// 人身上的亮度很接近，光晕是从亮到暗连续的，两者之间那一段的点最少
Vary vs_mask(uint id:SV_VertexID) {
    Vary o;o.uv=corner(id);o.pos=place(o.uv);
    float2 top=float2(0,0);int x;int y;
    [loop] for(y=0;y<40;y++) {[loop] for(x=0;x<72;x++) top=max(top,marked(float2((x+0.5)/72.0,(y+0.5)/40.0)));}
    float4 blue=float4(0,0,0,0);float4 red=float4(0,0,0,0);
    const float4 low=float4(0.46,0.56,0.66,0.76);
    [loop] for(y=0;y<40;y++) {[loop] for(x=0;x<72;x++) {
        float2 v=marked(float2((x+0.5)/72.0,(y+0.5)/40.0))/max(top,0.02);
        blue+=step(low,v.x)*step(v.x,low+0.10);red+=step(low,v.y)*step(v.y,low+0.10);
    }}
    // 差不多少时选中间
    const float4 bias=float4(3.0,0.5,0.0,2.0);blue+=bias;red+=bias;
    float2 cut=float2(0.51,0.51);float2 least=float2(blue.x,red.x);
    if(blue.y<least.x) {least.x=blue.y;cut.x=0.61;} if(blue.z<least.x) {least.x=blue.z;cut.x=0.71;} if(blue.w<least.x) cut.x=0.81;
    if(red.y<least.y) {least.y=red.y;cut.y=0.61;} if(red.z<least.y) {least.y=red.z;cut.y=0.71;} if(red.w<least.y) cut.y=0.81;
    o.stat=float4(top,cut);return o;
}
// waves = 敌人的框（中心、半宽高），burst = 角色的框
float inside(float2 uv,float4 box) {float2 d=abs(uv-box.xy)/max(box.zw,0.001);return max(d.x,d.y);}
float4 ps_mask(Vary i):SV_Target {
    float2 top=i.stat.xy;float2 limit=max(top*i.stat.zw,0.05);float2 soft=max(top*0.10,0.02);
    float2 here=smoothstep(limit-soft,limit+soft,marked(i.uv));
    // 周围一小圈里多数是人就算人（补针眼大的洞），几乎没有就不算（去掉零星的点）
    float2 around=float2(0,0);float2 wide=float2(0,0);
    // 没染上色的地方（头发、眼睛）：与隐藏后的画面相比，光晕改不了的颜色也变了
    float gone=0;float self=0;
    [loop] for(int k=0;k<33;k++) {
        float r=sqrt(k/33.0);float a=k*2.399963;float2 way=float2(cos(a)/aspect,sin(a))*r;
        around+=smoothstep(limit-soft,limit+soft,marked(i.uv+way*0.006))/33.0;
        wide+=smoothstep(limit-soft,limit+soft,marked(i.uv+way*0.075))/33.0;
        float2 at=i.uv+way*0.011;
        float3 d=abs((solid>0.5?t1.SampleLevel(smp,at,0).rgb:t0.SampleLevel(smp,at,0).rgb)-t2.SampleLevel(smp,at,0).rgb);
        // 只画人物时比较的是染过色的那张：红、蓝光晕几乎不动绿色，只看绿色的变化
        float most=max(d.r,max(d.g,d.b));
        float hit=solid>0.5?smoothstep(0.045,0.11,d.g-max(d.r,d.b)*0.25):smoothstep(0.016,0.055,most);
        gone+=hit/33.0;if(k==0) self=hit;
    }
    float2 m=max(here,smoothstep(0.55,0.75,around))*smoothstep(0.03,0.12,around);
    gone=max(solid>0.5?smoothstep(0.52,0.70,gone):smoothstep(0.34,0.52,gone),self*smoothstep(0.10,0.30,gone));
    float2 near=float2(inside(i.uv,burst),inside(i.uv,waves));
    if(solid>0.5) {
        // 没染色的部分归给旁边更多的那一个人；附近没有人就看在谁的框里，都不在就不要
        float free=gone*(1.0-max(m.x,m.y));float some=max(wide.x,wide.y);
        float2 whose=some>0.01?wide:1.0-near;
        m+=free*max(smoothstep(0.01,0.05,some),step(min(near.x,near.y),1.1))*(whose.x>=whose.y?float2(1,0):float2(0,1));
    }
    // 标记完全没出现才全靠隐藏法，按框分给两人
    if(top.x<0.10&&near.x<1.25&&near.x<=near.y) m.x=max(m.x,gone);
    if(top.y<0.10&&near.y<1.25&&near.y<near.x) m.y=max(m.y,gone);
    m=saturate(m);
    return float4(m.x*(1.0-m.y),m.y,0,1);
}
// 光晕：小图上做一次大范围模糊；r = 角色，g = 敌人（近），b = 敌人（远）
float4 ps_glow(Vary i):SV_Target {
    float3 sum=float3(0,0,0);float2 total=float2(0,0);
    [loop] for(int n=0;n<72;n++) {
        float r=sqrt((n+0.5)/72.0);float a=n*2.399963;
        float2 o=float2(cos(a)/aspect,sin(a))*r;
        float w=exp(-r*r*2.2);
        float2 tight=t0.SampleLevel(smp,i.uv+o*0.022,0).rg;
        float far=t0.SampleLevel(smp,i.uv+o*0.085,0).g;
        sum+=float3(tight,far)*w;total+=w;
    }
    return float4(sum/total.x,1);
}

// ───── 合成：t0 画面，t1 遮罩，t2 光晕，t3 大字距离场 ─────
float h1(float n) {return frac(sin(n*127.1+0.7)*43758.5453);}
float h2(float2 p) {return frac(sin(dot(p,float2(127.1,311.7)))*43758.5453);}
float noise(float2 p) {
    float2 i=floor(p);float2 f=frac(p);f=f*f*(3.0-2.0*f);
    return lerp(lerp(h2(i),h2(i+float2(1,0)),f.x),lerp(h2(i+float2(0,1)),h2(i+float2(1,1)),f.x),f.y);
}
float fbm(float2 p) {return noise(p)*0.5+noise(p*2.03+7.1)*0.27+noise(p*4.1+3.7)*0.15+noise(p*8.3+1.9)*0.08;}

// 整张图的平均亮度（stat.x）与角色身上的平均亮度（stat.y）：不同场地明暗差很多，按它调曝光
Vary vs_show(uint id:SV_VertexID) {
    Vary o;o.uv=corner(id);o.pos=place(o.uv);
    float sum=0;float body=0;float weight=0;
    [loop] for(int y=0;y<18;y++) {
        [loop] for(int x=0;x<32;x++) {
            float2 uv=float2((x+0.5)/32.0,(y+0.5)/18.0);
            float l=luma(t0.SampleLevel(smp,uv,0).rgb);float m=t1.SampleLevel(smp,uv,0).r*masked;
            sum+=l;body+=l*m;weight+=m;
        }
    }
    sum/=576.0;
    o.stat=float4(sum,weight>1.0?body/weight:sum,0,0);return o;
}
float lift(float l,float mean) {return 1.0-exp(-l*clamp(0.62/max(mean,0.02),1.0,9.0));}
// 每一行各自左右错开
float2 torn(float2 uv) {
    float fine=h2(float2(floor(uv.y*270.0),seed))-0.5;
    float coarse=h2(float2(floor(uv.y*36.0),seed+31.0))-0.5;
    float strong=h2(float2(floor(uv.y*11.0),seed+77.0));
    return float2(uv.x+(fine*0.9+coarse*0.8)*tear*(0.45+strong*1.1),uv.y);
}
// 大字的坐标：以屏幕中心为原点，单位是字高
float2 lettering(float2 uv) {
    float high=text_h*clamp(aspect/1.7778,0.6,1.35);
    float2 p=float2((uv.x-0.5)*aspect,uv.y-0.5)/high;
    return p;
}
float2 word(float2 p) {
    // 与 wipeout.rs 的 word_texture 对应：每字高 160 像素
    float2 uv=p*160.0/float2(1333.0,263.0)+0.5;
    float2 s=t3.SampleLevel(smp,uv,0).rg;
    float2 d=(0.5-s)*2.0*float2(0.06,0.50);
    if(any(abs(uv-0.5)>0.5)) d=float2(1.0,1.0);
    return d;
}
float3 gold(float x) {return lerp(float3(1.0,0.50,0.10),float3(1.0,0.93,0.13),smoothstep(-0.05,1.0,x));}

float3 stage(float2 uv,float4 stat) {
    float2 middle=float2(center_x,center_y);
    float2 q=(uv-middle)/zoom+middle;
    float3 shot=t0.SampleLevel(smp,q,0).rgb;
    float2 body=t1.SampleLevel(smp,q,0).rg*masked;
    float3 glow=t2.SampleLevel(smp,q,0).rgb*masked;
    float l=lift(luma(shot),stat.x);

    // 背景：远处罩橙黄的雾，近处的地面偏青；按地平线与相机高度算地面的远近
    float level=(horizon-center_y)*zoom+center_y;
    float below=max(uv.y-level,0.0005);
    float away=ground/below*0.5;
    float fog=1.0-exp(-pow(away/7.0,1.5));
    float3 sky=lerp(float3(0.40,0.26,0.075),float3(0.93,0.60,0.23),l*0.60+0.36);
    sky*=lerp(float3(0.98,0.93,0.86),float3(0.94,1.02,0.95),saturate(uv.y/max(level,0.05)));
    float3 near=lerp(float3(0.035,0.085,0.095),float3(0.40,0.55,0.53),l*l*0.55+l*0.45);
    float3 warm=lerp(near,sky,fog);
    // 灰度版：天空可以爆到全白，地面压暗
    float white=saturate(l*0.80+0.16+flash*(0.42+0.75*l)*smoothstep(-0.05,0.55,l+(1.0-uv.y)*0.35));
    float3 cold=lerp(lerp(float3(0.02,0.05,0.055),float3(0.52,0.58,0.57),l*l),float3(white,white,white*0.985),saturate(fog*0.9+flash*0.12));
    float3 c=lerp(warm,cold,mono);
    // 半灰时带一点奶油色
    float cream=saturate(mono*(1.0-mono)*3.2)*fog;
    c=lerp(c,c*float3(1.10,0.97,0.82)+float3(0.05,0.02,0.0),cream);
    c*=1.0-dusk*lerp(0.35,0.86,fog);

    // 冲击环：左右各一个，上下变淡
    if(ring_alpha>0.001) {
        float r=0;
        for(int side=0;side<2;side++) {
            float2 v=float2((uv.x-(side==0?0.285:0.715))*aspect,uv.y-0.5);
            float d=length(v);float thick=0.030+ring*0.10;
            float edge=smoothstep(thick,thick*0.35,abs(d-ring));
            r+=edge*pow(saturate(abs(v.x)/max(d,0.001)),1.6);
        }
        r=saturate(r)*ring_alpha;
        c=1.0-(1.0-c)*(1.0-r*lerp(float3(0.92,0.92,0.92),float3(0.95,0.62,0.10),ring_warm)*0.85);
    }

    // 大字：在背景之上、人物之下
    float2 p=lettering(uv);float2 d=word(p);
    float px=1.6/(height*text_h);
    float ink=smoothstep(px*0.6,-px*0.6,d.x);
    float reach=length(float2(uv.x-0.5,(uv.y-0.5)/aspect));
    float3 colour=gold(uv.x);float on=solid;
    if(solid<0.5) {
        float2 e=float2(0.004,-0.004);
        float w1=smoothstep(e.x,e.y,reach-waves.x)*step(0.001,waves.x);
        float w2=smoothstep(e.x,e.y,reach-waves.y)*step(0.001,waves.y);
        float w3=smoothstep(e.x,e.y,reach-waves.z)*step(0.001,waves.z);
        float w4=smoothstep(e.x,e.y,reach-waves.w)*step(0.001,waves.w);
        colour=lerp(float3(0.78,0.26,0.90),float3(1.0,0.22,0.32),smoothstep(0.15,0.75,uv.x));
        colour=lerp(colour,lerp(float3(0.10,0.16,0.70),float3(0.12,0.78,0.96),smoothstep(0.15,0.9,uv.x)),w2);
        colour=lerp(colour,float3(1,1,1),w3);
        colour=lerp(colour,gold(uv.x),w4);
        on=max(max(w1,w2),max(w3,w4));
    }
    on=max(on,step(0.3,dark));
    // 压黑途中先往橙褐色走
    colour*=lerp(float3(1,1,1),float3(1.0,0.66,0.62),sin(dark*3.14159)*0.9);
    colour=lerp(colour,lerp(float3(0.095,0.080,0.080),float3(0.05,0.075,0.080),mono),dark*dark*(3.0-2.0*dark));
    float shine=on*(1.0-dark);
    float halo=exp(-max(d.y,0.0)*7.5)*shine;
    c=1.0-(1.0-c)*(1.0-halo*float3(0.95,0.42,0.06)*0.55);
    c=lerp(c,colour,ink*on);
    float edge=smoothstep(px*1.5,px*0.3,abs(d.x))*outline*(1.0-on*(1.0-step(0.01,1.0-on)));
    // 背景越亮，描边越灰，爆白时也看得见
    c=lerp(c,lerp(float3(0.95,0.95,0.94),float3(0.50,0.50,0.49),smoothstep(0.62,0.92,luma(c))),edge*0.75*(1.0-on*ink));
    c+=ink*outline*(1.0-on)*0.055;

    // 角色：黑白，被身后的大字映上一点红
    float b=lift(luma(shot),stat.y*1.05);
    b=b*b*(3.0-2.0*b);
    float3 person=lerp(float3(0.085,0.085,0.10),float3(0.97,0.97,0.98),b);
    float behind=smoothstep(0.10,-0.04,d.y)*shine*(1.0-mono);
    person=1.0-(1.0-person)*(1.0-behind*float3(0.60,0.10,0.05)*0.28);
    person*=lerp(1.0,0.78,saturate(mono*flash));
    c=lerp(c,person,body.r);

    // 敌人：纯白剪影 + 光晕
    float bloom=saturate(glow.g*0.75+glow.b*0.55);
    c=1.0-(1.0-c)*(1.0-bloom*lerp(float3(1.0,0.90,0.70),float3(1,1,1),mono)*lerp(0.80,0.95,flash));
    c=lerp(c,float3(1,1,1),saturate(body.g*1.05));

    // 击杀瞬间怪身上的爆光（burst.w = 0 时没有）
    float blast=length(float2((uv.x-burst.x)*aspect,uv.y-burst.y))/max(burst.z,0.01);
    c=lerp(c,float3(1,1,1),saturate(1.35-blast)*burst.w);
    c+=exp(-min(blast,20.0)*1.1)*burst.w*0.55;
    return saturate(c);
}

// ───── 图卡：全部现算，没有外部图片 ─────
float loop_ring(float2 p,float2 at,float2 size,float warp) {
    float2 v=(p-at)/size;v+=(float2(noise(p*3.1+seed),noise(p*3.1+9.0+seed))-0.5)*warp*0.6+(float2(noise(p*21.0+seed),noise(p*21.0+4.0))-0.5)*0.16;
    return length(v);
}
float scratch(float2 p,float n,float slope,float spread) {
    float s=0;
    for(int k=0;k<14;k++) {
        float a=h1(k*3.1+n);float at=h1(k*7.7+n+4.0)*2.4-0.7;
        float lean=slope+(a-0.5)*spread;
        float d=abs(p.x-at-p.y*lean+(noise(float2(p.y*6.0,k+n))-0.5)*0.03);
        s=max(s,smoothstep(0.0035,0.0008,d)*(0.35+0.65*h1(k*1.9+n)));
    }
    return s;
}
float3 cards(float2 uv) {
    float2 p=float2((uv.x-0.5)*aspect,uv.y-0.5);
    float grit=h2(floor(uv*height/float2(3.0,3.0)*float2(aspect,1.0))+seed)-0.5;
    float grain=fbm(p*float2(3.2,4.4)+card*5.3+seed*0.13)+(noise(p*float2(26.0,60.0)+card)-0.5)*0.16+grit*0.13;
    float streak=fbm(p*float2(2.0,30.0)+card*2.0);
    float dots=0.5+0.5*sin((uv.x*aspect+uv.y)*height*0.85)*sin((uv.x*aspect-uv.y)*height*0.85);
    float3 c=float3(0,0,0);
    if(card<0.5||(card>2.5&&card<3.5)) {
        // 两个大环，灰 / 红
        float warm=step(2.5,card);
        float e=loop_ring(p,float2(-0.62+warm*0.16,-0.02+warm*0.10),float2(0.30,0.25),0.30);
        float f=loop_ring(p,float2(0.62,0.05-warm*0.08),float2(0.31,0.24),0.34);
        float r=max(smoothstep(0.32,0.20,abs(e-0.88)),smoothstep(0.32,0.20,abs(f-0.88)));
        float v=grain*0.75+streak*0.25;
        v=floor((v*0.85+r*0.62+0.05)*5.0)/5.0;
        v*=0.84+0.16*dots;
        c=lerp(float3(v,v,v),lerp(float3(0.10,0.02,0.02),float3(0.86,0.42,0.38),v),warm);
    } else if(card<1.5) {
        // 蓝底刮痕，两道白杠
        float v=floor((grain*0.8+streak*0.35)*4.0)/4.0;
        c=lerp(float3(0.27,0.35,0.56),float3(0.74,0.77,0.88),v);
        c=lerp(c,float3(0.96,0.97,1.0),max(scratch(p,3.0,1.9,2.6),scratch(p.yx,8.0,0.35,0.7)*0.9));
        float bar=max(step(abs(uv.y-0.666),0.078),step(abs(uv.y-0.272),0.008));
        c=lerp(c,float3(1,1,1),bar*(0.93+0.07*step(0.45,grain)));
    } else if(card<2.5) {
        // 黑底，隐约的大字与白色划痕
        float2 d=word(float2(p.x+0.10,p.y)/0.42);
        c=float3(0.17,0.155,0.16)*smoothstep(0.01,-0.01,d.x)*(0.55+0.45*streak);
        c+=scratch(p,21.0,1.1,1.4)*0.62+scratch(p.yx,33.0,0.30,0.5)*0.30;
    } else if(card<4.5) {
        // 暗红碎块里的方徽
        float v=step(0.47,grain);
        c=lerp(float3(0.01,0.01,0.012),lerp(float3(0.30,0.07,0.05),float3(0.17,0.15,0.16),step(0.52,streak)),v*step(abs(p.x),0.62+streak*0.4));
        float2 a=abs(p-float2(0,0.03));float box=max(a.x,a.y);
        float mark=smoothstep(0.035,0.028,abs(box-0.235));
        mark=max(mark,smoothstep(0.032,0.024,abs(abs(p.x)-(p.y+0.03)*0.9-0.02))*step(box,0.24));
        c=lerp(c,float3(0.62,0.60,0.60)*(0.7+0.3*streak),mark*step(0.30,grain+0.12));
    } else {
        // 灰底残影与放射划痕，逐张变暗
        float v=floor((grain*0.8+streak*0.3)*4.0)/4.0;
        float2 a=abs(float2(abs(p.x)-0.62,p.y-0.02));float box=max(a.x,a.y);
        float mark=smoothstep(0.045,0.038,abs(box-0.16))*step(5.5,card)*step(card,6.5);
        c=float3(0.155,0.150,0.145)*(v*0.9+0.25)+mark*0.18;
        float2 s=float2(p.x/(0.55+uv.y*0.9),uv.y);
        c+=scratch(s,51.0+card,0.0,0.25)*0.42*step(card,6.5);
        c*=card>6.5?0.45:1.0;
    }
    return saturate(c)*(0.95+0.05*dots);
}

// 图卡与正片分成两个着色器：写在一起时 Wine / Proton 自带的编译器会算错颜色
float4 ps_cards(Vary i):SV_Target {return float4(finish(cards(i.uv)*fade),1.0);}
float4 ps_show(Vary i):SV_Target {
    float2 uv=torn(i.uv);
    // 拖影：左右各取几次平均；不拖影时只取一次
    float taps=smear>0.0005?7.0:1.0;
    float3 c=float3(0,0,0);
    [loop] for(float k=0.5;k<taps;k+=1.0) c+=stage(uv+float2((k/taps-0.5)*smear,0),i.stat)/taps;
    // 细扫描线与颗粒
    c*=1.0-0.045*step(0.5,frac(i.pos.y*0.25));
    c+=(h2(i.pos.xy+seed)-0.5)*0.016;
    float2 v=i.uv-0.5;c*=1.0-dot(v,v)*0.22;
    return float4(finish(saturate(c)*fade),1.0);
}
