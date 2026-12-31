Texture2D<float4> desktop : register(t0);
StructuredBuffer<float4> boxes : register(t1);
RWStructuredBuffer<uint> leds : register(u0);
groupshared float3 sums[64];
[numthreads(8,8,1)]
void main(uint3 group:SV_GroupID, uint3 t:SV_GroupThreadID, uint i:SV_GroupIndex) {
    float4 box=boxes[group.x];
    uint w,h;
    desktop.GetDimensions(w,h);
    float2 uv=lerp(box.xy, box.zw, (float2(t.xy)+0.5)/8.0);
    bool probe=(box.x==box.z || box.y==box.w);
    if(probe) uv=lerp(box.xy,box.zw,(i+0.5)/64.0);
    uint2 size=uint2(w,h);
    uint2 xy=min((uint2)(uv*size),size-1);
    float3 c=desktop.Load(int3(xy,0)).rgb;
    sums[i]=probe ? (any(c > (14.5/255.0)) ? float3(1,0,0) : float3(0,0,0)) : c;
    GroupMemoryBarrierWithGroupSync();
    [unroll] for(uint j=32;j>0;j>>=1) {
        if(i<j) sums[i]+=sums[i+j];
        GroupMemoryBarrierWithGroupSync();
    }
    if(i==0) {
        uint3 col=(uint3)(saturate(sums[0]/64.0)*255.0+0.5001);
        leds[group.x]=probe ? (uint)sums[0].x : (col.x|(col.y<<8)|(col.z<<16));
    }
}
