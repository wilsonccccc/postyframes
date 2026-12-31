use super::*;

const TAU: f32 = std::f32::consts::TAU;

fn chance(x: i32, y: i32, z: u32) -> f32 {
    rough(x as u32, y as u32, z)
}

fn shone(c: Four, l: f32, ink: Rgb) -> Rgb {
    std::array::from_fn(|i| if l < 0.0 { c[i] * (1.0 + l) } else { c[i] + (ink[i] * c[3] - c[i]).max(0.0) * l.min(1.0) })
}

fn bent(map: &mut Pixmap, s: &Shape, p: &Place, f: impl Fn(f32, f32) -> (f32, f32, f32)) {
    let src = map.data_as_u8_slice().as_chunks::<4>().0.to_vec();
    let c = p.at.as_coeffs().map(|v| v as f32);
    let (left, top) = (p.own.x0 as f32, p.own.y0 as f32);
    rows(map, s, |x0, y, row| {
        for (i, o) in row.iter_mut().enumerate() {
            let (u, v) = s.inner(x0 + i, y);
            let (a, b, l) = f(u, v);
            let (a, b) = (a + left, b + top);
            let q = s.held(s.tap(&src, c[0] * a + c[2] * b + c[4], c[1] * a + c[3] * b + c[5]), o[3] as f32);
            *o = put(shone(q, l, [1.0; 3]), q[3].clamp(0.0, 255.0) as u8, x0 + i, y);
        }
    });
}

fn lights(map: &mut Pixmap, s: &Shape, ink: Rgb, dim: f32, f: impl Fn(f32, f32) -> f32) {
    over(map, s, |x, y, px| {
        let (u, v) = s.inner(x, y);
        let c = [0, 1, 2, 3].map(|i| px[i] as f32 * if i < 3 { 1.0 - dim } else { 1.0 });
        put(shone(c, f(u, v), ink), px[3], x, y)
    });
}

pub fn draw(map: &mut Pixmap, e: &Effect, s: &Shape, p: &Place) {
    let (w, h) = (s.own.width() as f32, s.own.height() as f32);
    let short = w.min(h);
    let (k, t) = (e.n[0] as f32, s.t as f32);
    let ink = flat(e.inks[0]);
    match e.spec().name {
        "ripple" => {
            let (cx, cy) = (e.n[1] as f32 * w, e.n[2] as f32 * h);
            bent(map, s, p, |u, v| {
                let (x, y) = (u - cx, v - cy);
                let d = x.hypot(y).max(1e-3) / short;
                let near = (-2.2 * d).exp() * smooth(0.0, 0.12, t * 0.75 - d);
                let wave = (d * 46.0 - t * 13.0).sin() * near * k;
                let push = wave * 0.035 * short;
                (u + x / (d * short) * push, v + y / (d * short) * push, (d * 46.0 - t * 13.0).cos() * near * k * 0.28)
            });
        }
        "liquid" => {
            let size = (e.n[1] as f32).max(1.0);
            bent(map, s, p, |u, v| {
                let (x, y) = (u / size, v / size);
                let two = |x: f32, y: f32, z: u32| cloud(x, y, z) * 0.75 + cloud(x * 2.1, y * 2.1, z + 20) * 0.25 - 0.5;
                let a = two(x + t * 0.3, y - t * 0.45, 61);
                let b = two(x - t * 0.35 + 9.0, y + t * 0.25, 62);
                (u + a * k * 1.5 * size, v + b * k * 1.5 * size, (a - b).max(0.0) * 0.3 * k)
            });
        }
        "haze" => bent(map, s, p, |u, v| {
            let low = smooth(0.25, 1.0, v / h) * k;
            let a = cloud(u / short * 9.0, v / short * 34.0 - t * 5.0, 63) - 0.5;
            (u + a * low * 0.035 * short, v + a * low * 0.012 * short, 0.0)
        }),
        "bend" => bent(map, s, p, |u, v| {
            let x = u / w * std::f32::consts::PI;
            (u, v + k * 0.25 * h * (x.sin() - 0.64), -0.35 * k.abs() * x.cos().powi(2))
        }),
        "fluted" => {
            let rib = (e.n[0] as f32).max(4.0);
            bent(map, s, p, |u, v| {
                let x = (u / rib).rem_euclid(1.0) - 0.5;
                let l = 0.18 * smooth(0.25, 0.5, -x) - 0.16 * smooth(0.2, 0.5, x);
                (u + rib * (x * 0.35 + 3.0 * x * x * x), v, l)
            });
        }
        "rain" => {
            let lean = (e.n[1] as f32).to_radians().tan();
            lights(map, s, ink, 0.12 * k, |u, v| {
                (0..3).map(|n| {
                    let near = (n + 1) as f32 / 3.0;
                    let wide = short * (0.016 + 0.034 * near);
                    let long = short * (0.35 + 0.75 * near);
                    let x = (u + v * lean) / wide;
                    let col = x.floor() as i32;
                    let y = v / long - t * (2.6 + 0.9 * near) + chance(col, n, 64) * 7.0;
                    if chance(col, y.floor() as i32 * 3 + n, 65) > 0.25 + 0.5 * k {
                        return 0.0;
                    }
                    let (dx, dy) = ((x - x.floor() - 0.5).abs() * wide, y - y.floor());
                    let thin = short * (0.0007 + 0.0016 * near);
                    smooth(thin * 1.8, thin * 0.4, dx) * smooth(0.55, 0.8, dy) * smooth(1.0, 0.97, dy) * (0.2 + 0.3 * near)
                }).sum::<f32>() * (0.4 + 0.6 * k)
            });
        }
        "snow" => lights(map, s, ink, 0.0, |u, v| {
            (0..4).map(|n| {
                let near = n as f32 / 3.0;
                let cell = short * (0.045 + 0.13 * near);
                let (x, y) = ((u - t * short * e.n[1] as f32 * (0.05 + 0.12 * near)) / cell, (v - t * short * (0.07 + 0.16 * near)) / cell);
                let (i, j) = (x.floor() as i32, y.floor() as i32);
                if chance(i * 5 + n, j, 66) > (0.1 + 0.6 * k) * (0.55 + 0.45 * near) {
                    return 0.0;
                }
                let r = 0.05 + 0.06 * chance(i, j * 5 + n, 67);
                let sway = 0.12 * (t * 1.7 + TAU * chance(i, j, 68)).sin();
                let cx = 0.34 + 0.32 * chance(i, j * 3 + n, 69) + sway;
                let cy = 0.22 + 0.56 * chance(i * 3 + n, j, 70);
                let d = (x - x.floor() - cx).hypot(y - y.floor() - cy);
                let soft = 0.25 + 0.75 * near;
                smooth(r * (1.0 + soft), r * (1.0 - soft * 0.8), d) * (0.6 + 0.3 * near)
            }).fold(0.0, f32::max)
        }),
        "lights" => {
            let size = (e.n[1] as f32).max(4.0);
            lights(map, s, ink, 0.0, |u, v| {
                (0..2).map(|n| {
                    let cell = size * (1.7 + 0.9 * n as f32);
                    let (x, y) = (u / cell + 0.3 * n as f32, (v + t * short * (0.012 + 0.014 * n as f32)) / cell);
                    let (i, j) = (x.floor() as i32, y.floor() as i32);
                    if chance(i * 3 + n, j, 71) > 0.42 {
                        return 0.0;
                    }
                    let r = (0.16 + 0.16 * chance(i, j * 3 + n, 72)) * cell;
                    let (cx, cy) = (0.35 + 0.3 * chance(i, j, 73), 0.35 + 0.3 * chance(j, i, 74));
                    let d = (x - x.floor() - cx).hypot(y - y.floor() - cy) * cell;
                    let beat = 0.6 + 0.4 * (t * 1.1 + TAU * chance(i, j, 75)).sin();
                    let edge = (size * 0.03).max(1.0);
                    smooth(r, r - edge, d) * (0.75 + 0.3 * smooth(r - 5.0 * edge, r, d)) * beat
                }).sum::<f32>() * k
            });
        }
        "shine" => {
            let (sn, cs) = 20f32.to_radians().sin_cos();
            let far = w * cs + h * sn;
            lights(map, s, ink, 0.0, |u, v| {
                let x = (u * cs + v * sn) / far - (-0.35 + 1.7 * k);
                let bell = |a: f32| (-(x / a).powi(2)).exp();
                0.55 * bell(0.022) + 0.3 * bell(0.11) + 0.16 * bell(0.3)
            });
        }
        _ => {}
    }
}
