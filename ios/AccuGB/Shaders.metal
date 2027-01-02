#include <metal_stdlib>
using namespace metal;

struct VertexOut {
    float4 position [[position]];
    float2 uv;
};

struct ShaderUniforms {
    float2 srcSize;
    float2 dstSize;
    int preset;
    int pad;
};

vertex VertexOut vs_main(uint vertexID [[vertex_id]]) {
    constexpr float2 positions[6] = {
        float2(-1.0, -1.0),
        float2( 1.0, -1.0),
        float2(-1.0,  1.0),
        float2(-1.0,  1.0),
        float2( 1.0, -1.0),
        float2( 1.0,  1.0)
    };
    constexpr float2 uvs[6] = {
        float2(0.0, 1.0),
        float2(1.0, 1.0),
        float2(0.0, 0.0),
        float2(0.0, 0.0),
        float2(1.0, 1.0),
        float2(1.0, 0.0)
    };
    VertexOut out;
    out.position = float4(positions[vertexID], 0.0, 1.0);
    out.uv = uvs[vertexID];
    return out;
}

fragment float4 fs_main(
    VertexOut in [[stage_in]],
    texture2d<float> tex [[texture(0)]],
    constant ShaderUniforms &u [[buffer(0)]]
) {
    constexpr sampler sampNearest(coord::normalized, address::clamp_to_edge, filter::nearest);
    constexpr sampler sampLinear(coord::normalized, address::clamp_to_edge, filter::linear);

    float2 px = in.uv * u.srcSize;
    float2 cell = fract(px);
    float2 texel = float2(1.0) / u.srcSize;
    float3 base = tex.sample(sampNearest, in.uv).rgb;

    if (u.preset == 1) {
        float edgeX = smoothstep(0.0, 0.14, cell.x) * (1.0 - smoothstep(0.86, 1.0, cell.x));
        float edgeY = smoothstep(0.0, 0.14, cell.y) * (1.0 - smoothstep(0.86, 1.0, cell.y));
        float dotMask = mix(0.76, 1.04, edgeX * edgeY);
        float3 glow = (
            tex.sample(sampLinear, in.uv + float2( texel.x, 0.0)).rgb +
            tex.sample(sampLinear, in.uv + float2(-texel.x, 0.0)).rgb +
            tex.sample(sampLinear, in.uv + float2(0.0,  texel.y)).rgb +
            tex.sample(sampLinear, in.uv + float2(0.0, -texel.y)).rgb
        ) * 0.25;
        return float4(clamp(base * dotMask + glow * 0.12, 0.0, 1.0), 1.0);
    }

    if (u.preset == 2) {
        float3 bleedL = tex.sample(sampNearest, in.uv - float2(texel.x, 0.0)).rgb;
        float3 bleedR = tex.sample(sampNearest, in.uv + float2(texel.x, 0.0)).rgb;
        float3 blended = base * 0.84 + (bleedL + bleedR) * 0.08;
        float sub = cell.x * 3.0;
        float3 mask = sub < 1.0
            ? float3(1.12, 0.84, 0.84)
            : (sub < 2.0 ? float3(0.84, 1.12, 0.84) : float3(0.84, 0.84, 1.12));
        float rowGap = mix(0.84, 1.0, smoothstep(0.0, 0.12, cell.y) * (1.0 - smoothstep(0.88, 1.0, cell.y)));
        return float4(clamp(blended * mask * rowGap, 0.0, 1.0), 1.0);
    }

    if (u.preset == 3) {
        float scan = 0.82 + 0.18 * cos((cell.y - 0.5) * 6.2831853);
        float sub = fract(in.uv.x * u.dstSize.x / 3.0);
        float3 grille = sub < 0.333
            ? float3(1.08, 0.90, 0.90)
            : (sub < 0.666 ? float3(0.90, 1.08, 0.90) : float3(0.90, 0.90, 1.08));
        float3 bloom = tex.sample(sampLinear, in.uv).rgb;
        float2 centered = in.uv - float2(0.5);
        float vig = clamp(1.0 - dot(centered, centered) * 0.25, 0.80, 1.0);
        return float4(clamp((base * 0.86 + bloom * 0.16) * scan * grille * vig, 0.0, 1.0), 1.0);
    }

    return float4(base, 1.0);
}
