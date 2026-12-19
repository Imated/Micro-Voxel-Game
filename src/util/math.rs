use glam::{FloatExt, Vec2, Vec2Swizzles, Vec3Swizzles, Vec4, Vec4Swizzles, vec2, vec4};

const RANDOM_SCALE: Vec4 = vec4(0.1031, 0.1030, 0.0973, 0.1099);

const CLOUD_COVERAGE_BOTTOM: f32 = 0.5;
const CLOUD_COVERAGE_TOP: f32 = 0.9;
const CLOUD_TAPER_POWER: f32 = 2.5;
const CLOUD_LAYERS: i32 = 20;

pub fn random2(st: Vec2) -> f32 {
    let mut p3 = (st.xyx() * RANDOM_SCALE.xyz()).fract();
    p3 += p3.dot(p3.yzx() + 33.33);
    ((p3.x + p3.y) * p3.z).fract()
}

pub fn cloud_value_noise(p: Vec2, period: f32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let corner = |o: Vec2| random2((i + o).rem_euclid(Vec2::splat(period)));
    corner(vec2(0.0, 0.0))
        .lerp(corner(vec2(1.0, 0.0)), u.x)
        .lerp(
            corner(vec2(0.0, 1.0)).lerp(corner(vec2(1.0, 1.0)), u.x),
            u.y,
        )
}

const CLOUD_NOISE_SCALE: f32 = 20.0;

pub fn cloud_coverage(xz: Vec2, size: u32) -> f32 {
    let mut period = (size as f32 / CLOUD_NOISE_SCALE).round().max(1.0);
    let mut offset = 0.0;
    let mut sum = 0.0;
    let mut amp = 0.5;
    for _ in 0..3 {
        let p = xz * (period / size as f32) + offset;
        sum = cloud_value_noise(p, period).mul_add(amp, sum);
        period *= 2.0;
        offset += 17.0;
        amp *= 0.5;
    }
    sum / 0.875
}

pub const NO_CLOUD: u8 = u8::MAX;

pub fn cloud_top_layer(xz: Vec2, size: u32) -> u8 {
    let coverage = cloud_coverage(xz, size);
    if coverage <= CLOUD_COVERAGE_BOTTOM {
        return NO_CLOUD;
    }
    let t = ((coverage - CLOUD_COVERAGE_BOTTOM) / (CLOUD_COVERAGE_TOP - CLOUD_COVERAGE_BOTTOM))
        .saturate();
    let h_top = t.powf(1.0 / CLOUD_TAPER_POWER);
    (h_top * (CLOUD_LAYERS - 1) as f32).floor() as u8
}
