// 画面信号：0 = 普通，1 = HDR10（PQ 编码，Rec.2020 色域），2 = scRGB（线性，1.0 = 80 尼特）。
// signal_in 把画面换成普通的伽马编码（1.0 = 界面的白，亮部可以超过 1，色域不变），signal_out 换回去。
static const float HDR_WHITE=203.0; // 界面的白有多亮（尼特），BT.2408 的参考白
static const float3x3 TO_2020={0.6274039,0.3292830,0.0433131, 0.0690973,0.9195404,0.0113623, 0.0163914,0.0880133,0.8955953};
static const float3x3 TO_709={1.6604910,-0.5876411,-0.0728499, -0.1245505,1.1328999,-0.0083494, -0.0181508,-0.1005789,1.1187297};
float3 bend(float3 v,float p) {return sign(v)*pow(abs(v)+1e-9,p);}
float3 pq_encode(float3 nits) {
    float3 y=pow(saturate(nits/10000.0)+1e-9,0.1593017578125);
    return pow((0.8359375+18.8515625*y)/(1.0+18.6875*y),78.84375);
}
float3 pq_decode(float3 v) {
    float3 p=pow(saturate(v)+1e-9,1.0/78.84375);
    return 10000.0*pow(max(p-0.8359375,0.0)/(18.8515625-18.6875*p)+1e-12,1.0/0.1593017578125);
}
float3 signal_in(float3 c,float kind) {
    float3 plain=bend((kind<1.5?pq_decode(c):c*80.0)/HDR_WHITE,1.0/2.2);
    return kind<0.5?c:plain;
}
float3 signal_out(float3 c,float kind) {
    float3 nits=bend(c,2.2)*HDR_WHITE;
    float3 coded=kind<1.5?pq_encode(nits):nits/80.0;
    return kind<0.5?c:coded;
}
// 画面换到普通色域（Rec.709），超出色域的部分是负数，不裁掉，换回去还是原样
float3 signal_to_709(float3 c,float kind) {
    float3 narrow=bend(mul(TO_709,bend(c,2.2)),1.0/2.2);
    return kind>0.5&&kind<1.5?narrow:c;
}
// 普通颜色（Rec.709）放进画面的色域
float3 plain_to_signal(float3 c,float kind) {
    float3 wide=bend(mul(TO_2020,bend(c,2.2)),1.0/2.2);
    return kind>0.5&&kind<1.5?wide:c;
}
// 画面压回普通颜色：高光在 0.8 以上慢慢收，不会一片死白
float3 signal_to_plain(float3 c,float kind) {
    float3 seen=max(signal_to_709(c,kind),0.0);
    float3 rolled=seen<0.8?seen:1.0-0.2*exp((0.8-seen)/0.2);
    return kind<0.5?saturate(c):rolled;
}
