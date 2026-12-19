// Minimal AgX tonemapper (Benjamin Wrensch's polynomial fit of Troy Sobotka's AgX).
// https://iolite-engine.com/blog_posts/minimal_agx_implementation
// Input: linear Rec.709 HDR. Output: linear Rec.709 in [0, 1] (for an sRGB swapchain).

const AGX_MIN_EV: f32 = -12.47393;
const AGX_MAX_EV: f32 = 4.026069;

// 6th order polynomial approximation of the AgX base contrast curve
fn agx_default_contrast(x: vec3f) -> vec3f {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x
        - 0.00232;
}

fn agx(color: vec3f) -> vec3f {
    // WGSL matrices are column-major: each vec3 below is a column
    let inset = mat3x3<f32>(
            vec3f(0.842479062253094, 0.0423282422610123, 0.0423756549057051),
            vec3f(0.0784335999999992, 0.878468636469772, 0.0784336),
            vec3f(0.0792237451477643, 0.0791661274605434, 0.879142973793104),
        );
    var c = inset * color;
    c = clamp(log2(max(c, vec3f(1e-10))), vec3f(AGX_MIN_EV), vec3f(AGX_MAX_EV));
    c = (c - AGX_MIN_EV) / (AGX_MAX_EV - AGX_MIN_EV);
    return agx_default_contrast(c);
}

fn agx_eotf(c: vec3f) -> vec3f {
    let outset = mat3x3<f32>(
            vec3f(1.19687900512017, -0.0528968517574562, -0.0529716355144438),
            vec3f(-0.0980208811401368, 1.15190312990417, -0.0980434501171241),
            vec3f(-0.0990297440797205, -0.0989611768448433, 1.15107367264116),
        );
    // back to linear for the sRGB swapchain
    return pow(max(outset * c, vec3f(0.0)), vec3f(2.2));
}

fn agx_look(c: vec3f, saturation: f32, contrast: f32) -> vec3f {
    let v = pow(max(c, vec3f(0.0)), vec3f(contrast));
    let luma = dot(v, vec3f(0.2126, 0.7152, 0.0722));
    return luma + saturation * (v - luma);
}

fn tonemapAgX3(color: vec3f) -> vec3f {
    return agx_eotf(agx_look(agx(color), 1.5, 1.1));
}
