import package::types::LodParams;

fn select_lod(p: LodParams, t: f32) -> u32 {
    let footprint = (p.t_offset + t) * p.pixel_angle;
    let lod_f = log2(max(footprint, 1e-6)) + p.bias + p.noise;
    return clamp(u32(max(floor(lod_f), 0.0)), p.min_lod, 3u);
}
