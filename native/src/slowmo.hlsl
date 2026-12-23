// 见切·时隙：轻微的子弹时间。画面褪成灰白（只会变亮，不压暗），四周带一点往外的拖影；触发时从角色身上荡开一圈波纹
cbuffer C:register(b0) {
    float amount,aspect,ripple,signal; // amount 整体强度 0–1；ripple 波纹进度 0–1（到 1 就没了）；signal 画面信号，见 hudhook 的 hdr.hlsl
    float2 center,pad2;               // 角色在画面里的位置
};
Texture2D t0:register(t0);
SamplerState smp:register(s0);
struct Vary {float4 pos:SV_Position;float2 uv:TEXCOORD0;};

Vary vs_main(uint id:SV_VertexID) {
    Vary o;o.uv=float2((id<<1)&2,id&2);o.pos=float4(o.uv*float2(2,-2)+float2(-1,1),0,1);return o;
}
float4 ps_main(Vary i):SV_Target {
    float2 uv=i.uv;
    // 波纹：先快后慢地往外走，越远越淡
    float2 away=(uv-center)*float2(aspect,1);float r=length(away);
    float go=1.0-(1.0-ripple)*(1.0-ripple);float span=0.035+0.075*go;
    float ring=(r-go*1.25)/span;float wave=exp(-ring*ring)*(1.0-ripple)*step(ripple,0.999);
    uv-=away/max(r,0.001)/float2(aspect,1)*wave*0.013;
    // 拖影只在四周，而且很短：左上角的血条要始终看得清
    float2 side=i.uv-0.5;float edge=smoothstep(0.42,1.10,length(side*float2(1.25,1.0))*1.55)*amount;
    float3 sum=float3(0,0,0);float3 total=float3(0,0,0);
    [loop] for(int k=0;k<8;k++) {
        float t=k/7.0;
        // 红色偏外、蓝色偏内，边缘有一点点色散
        float3 w=float3(1.0-0.55*t,1.0-0.55*abs(t*2.0-1.0),0.45+0.55*t);
        sum+=signal_to_709(signal_in(t0.SampleLevel(smp,uv-side*edge*0.014*t,0).rgb,signal),signal)*w;total+=w;
    }
    float3 c=sum/total;
    float light=dot(c,float3(0.299,0.587,0.114));
    // 褪色；正红（血条、血迹）多留一些颜色，灰底上才看得清还剩多少血
    float red=smoothstep(0.10,0.60,(c.r-2.0*max(c.g,c.b))/max(c.r,0.02));
    c=lerp(c,light.xxx,(0.80-0.45*red)*amount);
    // 泛白：中间调抬一点，四周多蒙一层白。白随画面亮度给，暗处不会发雾
    // HDR 的亮部可以超过 1，保持原样
    c=lerp(c,max(c,sqrt(saturate(c))),0.22*amount*saturate(0.35+light*2.0));
    c=lerp(c,max(c,1.0),(0.03*amount+0.16*edge)*saturate(0.12+light*1.8));
    c+=wave*(c*0.30+0.022);
    return float4(signal_out(signal<0.5?saturate(c):plain_to_signal(c,signal),signal),1);
}
