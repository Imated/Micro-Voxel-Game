import package::constants::{EPSILON, PI};

fn D(alpha: f32, N: vec3<f32>, H: vec3<f32>) -> f32 {
    let numerator = alpha * alpha;
    let N_dot_H = max(dot(N, H), 0.0);
    let inner = N_dot_H * N_dot_H * (numerator - 1.0) + 1.0;
    let denominator = max(PI * inner * inner, EPSILON);
    return numerator / denominator;
}

fn G1(alpha: f32, N: vec3<f32>, X: vec3<f32>) -> f32 {
    let numerator = max(dot(N, X), 0.0);

    let k = alpha / 2.0;
    let denominator = max(numerator * (1.0 - k) + k, EPSILON);
    return numerator / denominator;
}

fn G(alpha: f32, N: vec3<f32>, V: vec3<f32>, L: vec3<f32>) -> f32 {
    return G1(alpha, N, V) * G1(alpha, N, L);
}

fn F(F0: vec3<f32>, V: vec3<f32>, H: vec3<f32>) -> vec3<f32> {
    let m = 1.0 - max(dot(V, H), 0.0);
    let m2 = m * m;
    return F0 + (vec3<f32>(1.0) - F0) * (m2 * m2 * m);
}
