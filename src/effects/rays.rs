use super::*;

type Spot = (f32, f32);

fn chance(x: i32, y: i32, z: u32) -> f32 {
    rough(x as u32, y as u32, z)
}

fn place(p: &Place, u: f64, v: f64) -> Spot {
    let at = p.at * vello_cpu::kurbo::Point::new(p.own.x0 + p.own.width() * u, p.own.y0 + p.own.height() * v);
    (at.x as f32, at.y as f32)
}

fn sum(n: usize, take: impl Fn(f32) -> Four) -> Four {
    let mut sum = [0.0; 4];
    for i in 0..n {
        let c = take((i as f32 + 0.5) / n as f32 - 0.5);
        (0..4).for_each(|k| sum[k] += c[k]);
    }
    sum.map(|v| v / n as f32)
}

fn smeared(map: &mut Pixmap, s: &Shape, long: impl Fn(f32, f32) -> f32, path: impl Fn(f32, f32, f32) -> Spot) {
    let src = map.data_as_u8_slice().as_chunks::<4>().0.to_vec();
    let mut wide = Small::mean(map, 2, same);
    let mid = |i: usize, j: usize| (i as f32 * 2.0 + 1.0, j as f32 * 2.0 + 1.0);
    let (ys, xs) = (s.y.start / 2..s.y.end.div_ceil(2), s.x.start / 2..s.x.end.div_ceil(2));
    let most = [(s.x.start, s.y.start), (s.x.end, s.y.start), (s.x.start, s.y.end), (s.x.end, s.y.end)].iter().map(|c| long(c.0 as f32, c.1 as f32)).fold(0.0, f32::max);
    let turns = if most > 8.0 { (most / 2.5).log2().ceil().clamp(1.0, 9.0) as i32 } else { 0 };
    let mut next = Small { w: wide.w, h: wide.h, k: 2, px: wide.px.clone() };
    for turn in 0..turns {
        let f = 0.25 * 0.5f32.powi(turn);
        for j in ys.clone() {
            for i in xs.clone() {
                let (x, y) = mid(i, j);
                let n = j * wide.w + i;
                next.px[n] = if long(x, y) * f < 0.6 {
                    wide.px[n]
                } else {
                    let get = |(a, b): Spot| if s.full { wide.at(a.clamp(s.edge[0] + 1.0, s.edge[1] - 1.0), b.clamp(s.edge[2] + 1.0, s.edge[3] - 1.0)) } else { wide.at(a, b) };
                    let (a, b) = (get(path(x, y, f)), get(path(x, y, -f)));
                    std::array::from_fn(|k| (a[k] + b[k]) * 0.5)
                };
            }
        }
        std::mem::swap(&mut wide, &mut next);
    }
    rows(map, s, |x0, y, row| {
        for (i, o) in row.iter_mut().enumerate() {
            let (a, b) = ((x0 + i) as f32 + 0.5, y as f32 + 0.5);
            let far = long(a, b);
            let k = smooth(8.0, 16.0, far);
            let near = if k < 1.0 {
                sum(((far / 2.5) as usize).clamp(1, 7), |f| {
                    let (a, b) = path(a, b, f);
                    s.tap(&src, a, b)
                })
            } else {
                [0.0; 4]
            };
            let soft = if k > 0.0 { wide.at(a, b) } else { [0.0; 4] };
            let c = s.held(std::array::from_fn(|n| near[n] + (soft[n] - near[n]) * k), o[3] as f32);
            *o = put([c[0], c[1], c[2]], c[3].clamp(0.0, 255.0).round() as u8, x0 + i, y);
        }
    });
}

fn screened(px: Px, l: Rgb, x: usize, y: usize) -> Px {
    let a = px[3] as f32;
    put(std::array::from_fn(|i| px[i] as f32 + (a - px[i] as f32) * l[i].clamp(0.0, 1.0)), px[3], x, y)
}

fn bolt(seed: i32, short: f32, high: f32) -> Vec<(Spot, Spot, f32)> {
    let mut out = vec![];
    let mut open = vec![((0.0, 0.0), (short * 0.24 * (chance(seed, 1, 81) - 0.5), high), 1.0f32, 0)];
    while let Some((a, b, wide, step)) = open.pop() {
        let mut line = vec![a, b];
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        for level in 0..6 {
            let push = long * 0.16 * 0.56f32.powi(level);
            line = line.windows(2).enumerate().flat_map(|(i, p)| {
                let (dx, dy) = (p[1].0 - p[0].0, p[1].1 - p[0].1);
                let n = dx.hypot(dy).max(1e-3);
                let off = (chance(i as i32 + step * 977, level * 31 + seed, 82) - 0.5) * 2.0 * push;
                [p[0], ((p[0].0 + p[1].0) / 2.0 - dy / n * off, (p[0].1 + p[1].1) / 2.0 + dx / n * off)]
            }).chain([b]).collect();
        }
        if step < 1 {
            for k in 0..4 {
                let i = line.len() * (2 + k * 2) / 11;
                let side = if (k + seed as usize).is_multiple_of(2) { 1.0 } else { -1.0 };
                let far = long * (0.18 + 0.2 * chance(k as i32, seed, 83));
                open.push((line[i], (line[i].0 + side * far * 0.7, line[i].1 + far * 0.8), wide * 0.42, k as i32 + 1));
            }
        }
        let n = line.len() as f32;
        out.extend(line.windows(2).enumerate().map(|(i, p)| (p[0], p[1], wide * (1.0 - 0.55 * i as f32 / n))));
    }
    out
}

pub fn draw(map: &mut Pixmap, e: &Effect, s: &Shape, p: &Place) {
    let (w, h) = (s.own.width() as f32, s.own.height() as f32);
    let short = w.min(h);
    let scale = s.scale as f32;
    let k = e.n[0] as f32;
    let ink = flat(e.inks[0]);
    match e.spec().name {
        "zoom-blur" => {
            let c = place(p, e.n[1], e.n[2]);
            smeared(map, s, |x, y| (x - c.0).hypot(y - c.1) * k * 0.5, |x, y, f| {
                let z = 1.0 + k * 0.5 * f;
                (c.0 + (x - c.0) * z, c.1 + (y - c.1) * z)
            });
        }
        "spin-blur" => {
            let c = place(p, e.n[1], e.n[2]);
            let wide = k.to_radians();
            smeared(map, s, |x, y| (x - c.0).hypot(y - c.1) * wide.abs(), |x, y, f| {
                let (sn, cs) = (wide * f).sin_cos();
                let (x, y) = (x - c.0, y - c.1);
                (c.0 + x * cs - y * sn, c.1 + x * sn + y * cs)
            });
        }
        "rays" => {
            let n = ((short * scale / 135.0) as usize).clamp(2, 12);
            let c = place(p, e.n[1], e.n[2]);
            let grey = |c: Four| if c[3] < 1.0 { 0.0 } else { (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / c[3] };
            let mut bright = Small::mean(map, n, same);
            let usual = bright.px.iter().map(|c| grey(*c)).sum::<f32>() / bright.px.len() as f32;
            let from = (usual + 0.12).clamp(0.5, 0.9);
            bright.px.iter_mut().for_each(|c| {
                let l = smooth(from, 1.0, grey(*c));
                *c = [c[0] * l / 255.0, c[1] * l / 255.0, c[2] * l / 255.0, 0.0];
            });
            let mut beams = Small { w: bright.w, h: bright.h, k: n, px: vec![[0.0; 4]; bright.px.len()] };
            for (i, o) in beams.px.iter_mut().enumerate() {
                let (x, y) = (((i % bright.w) as f32 + 0.5) * n as f32, ((i / bright.w) as f32 + 0.5) * n as f32);
                let mut fade = 1.0;
                for i in 0..48 {
                    let z = 1.0 - 0.85 * i as f32 / 48.0;
                    let q = bright.at(c.0 + (x - c.0) * z, c.1 + (y - c.1) * z);
                    (0..3).for_each(|m| o[m] += q[m] * fade / 14.0);
                    fade *= 0.955;
                }
            }
            let beams = beams.soft(short * scale * 0.004);
            over(map, s, |x, y, px| {
                let l = beams.at(x as f32 + 0.5, y as f32 + 0.5);
                screened(px, [0, 1, 2].map(|i| l[i] * k * 1.6), x, y)
            });
        }
        "sparkle" => {
            const N: usize = 6;
            let small = Small::mean(map, N, |c| [(0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / 255.0, c[3] / 255.0, 0.0, 0.0]);
            let most = small.px.iter().map(|c| c[1]).fold(0.0, f32::max);
            let grey = |c: &Four| if c[1] > 1e-4 { c[0] / c[1] } else { 0.0 };
            let around = Small { w: small.w, h: small.h, k: N, px: small.px.clone() }.soft(short * scale * 0.05);
            let mut all: Vec<(f32, usize)> = small.px.iter().zip(&around.px).enumerate().filter(|(_, (a, _))| a[1] > most * 0.95).map(|(i, (a, b))| (i, grey(a), grey(b))).filter(|(_, a, b)| *a > 0.4 && a - b > 0.03).map(|(i, a, b)| (a * 0.4 + (a - b), i)).collect();
            all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            let mut spots: Vec<Spot> = vec![];
            for (_, i) in all {
                let q = ((i % small.w * N) as f32 + 3.0, (i / small.w * N) as f32 + 3.0);
                if spots.len() < 6 && spots.iter().all(|o| (o.0 - q.0).hypot(o.1 - q.1) > short * scale * 0.13) {
                    spots.push(q);
                }
            }
            let stars: Vec<(Spot, f32, f32)> = spots.iter().enumerate().map(|(i, q)| {
                let beat = 0.12 + 0.88 * (s.t as f32 * 2.1 + i as f32 * 1.9).sin().max(0.0).powi(2);
                (*q, beat * k, short * scale * 0.075 * (0.6 + 0.4 * beat) * if i % 2 == 0 { 1.0 } else { 0.7 })
            }).collect();
            let thin = (short * scale * 0.003).max(1.0);
            over(map, s, |x, y, px| {
                let l = stars.iter().filter(|o| o.1 > 0.01).map(|(q, a, long)| {
                    let (dx, dy) = ((x as f32 + 0.5 - q.0).abs(), (y as f32 + 0.5 - q.1).abs());
                    if dx.max(dy) > long * 4.0 {
                        return 0.0;
                    }
                    let arm = |a: f32, b: f32| (-(a / long) * 2.2).exp() * (-(b / (thin * (1.0 - a / long / 5.0).max(0.2))).powi(2)).exp();
                    a * (arm(dx, dy) + arm(dy, dx) + 0.45 * (-(dx * dx + dy * dy) / (long * long * 0.12)).exp())
                }).sum::<f32>();
                if l < 0.004 { px } else { screened(px, ink.map(|c| c * l), x, y) }
            });
        }
        "drops" => {
            let src = map.data_as_u8_slice().as_chunks::<4>().0.to_vec();
            let mist = Small::mean(map, 4, same).soft(short * scale * 0.008);
            let c = p.at.as_coeffs().map(|v| v as f32);
            let (left, top) = (p.own.x0 as f32, p.own.y0 as f32);
            rows(map, s, |x0, y, row| {
                for (i, o) in row.iter_mut().enumerate() {
                    let q = s.held(mist.at((x0 + i) as f32 + 0.5, y as f32 + 0.5), o[3] as f32);
                    *o = put([q[0], q[1], q[2]], q[3].clamp(0.0, 255.0).round() as u8, x0 + i, y);
                }
            });
            let wide = map.width() as usize;
            let out = map.data_as_u8_slice_mut().as_chunks_mut::<4>().0;
            for n in [2, 1, 0] {
                let cell = short * [0.15, 0.075, 0.034][n as usize];
                for gy in 0..(h / cell).ceil() as i32 {
                    for gx in 0..(w / cell).ceil() as i32 {
                        if chance(gx * 3 + n, gy, 84) > 0.2 + 0.45 * k {
                            continue;
                        }
                        let r = cell * (0.2 + 0.2 * chance(gx, gy * 3 + n, 85));
                        let mid = ((gx as f32 + 0.42 + 0.16 * chance(gx, gy, 86)) * cell, (gy as f32 + 0.45 + 0.1 * chance(gy, gx, 87)) * cell);
                        let at = (c[0] * (mid.0 + left) + c[2] * (mid.1 + top) + c[4], c[1] * (mid.0 + left) + c[3] * (mid.1 + top) + c[5]);
                        let far = r * 1.12 * c[..4].iter().fold(0.0f32, |a, b| a.max(b.abs())) * 1.42 + 1.0;
                        let span = |v: f32, r: &std::ops::Range<usize>| ((v - far).max(r.start as f32) as usize).min(r.end)..((v + far).max(0.0) as usize + 1).min(r.end);
                        for y in span(at.1, &s.y) {
                            for x in span(at.0, &s.x) {
                                let (u, v) = s.inner(x, y);
                                let (dx, dy) = ((u - mid.0) / r, (v - mid.1) / (r * 1.12));
                                let d = dx.hypot(dy);
                                let o = &mut out[y * wide + x];
                                if d >= 1.0 || o[3] == 0 {
                                    continue;
                                }
                                let bow = 0.96 + 2.72 * d * d;
                                let (a, b) = ((mid.0 - dx * r * bow).clamp(0.0, w) + left, (mid.1 - dy * r * bow).clamp(0.0, h) + top);
                                let q = s.tap(&src, c[0] * a + c[2] * b + c[4], c[1] * a + c[3] * b + c[5]);
                                let own = o[3] as f32;
                                let (k, rest) = if q[3] > own { (own / q[3], 0.0) } else { (1.0, 1.0 - q[3] / own) };
                                let q: Rgb = std::array::from_fn(|i| q[i] * k + o[i] as f32 * rest);
                                let rim = smooth(0.62, 1.0, d) * (0.5 - 0.35 * dy);
                                let glint = smooth(0.24, 0.1, (dx + 0.36).hypot(dy + 0.42)) * 0.9 + smooth(0.8, 0.95, d) * smooth(0.1, 0.9, dy) * 0.25;
                                let soft = smooth(1.0, 1.0 - (2.0 / (r * scale)).min(0.5), d);
                                let full = o[3] as f32;
                                *o = put(std::array::from_fn(|i| {
                                    let v = q[i] * (1.0 - rim);
                                    o[i] as f32 + (v + (full - v) * glint - o[i] as f32) * soft
                                }), o[3], x, y);
                            }
                        }
                    }
                }
            }
        }
        "lightning" => {
            let (from, seed) = (e.n[1] as f32 * w, e.n[2] as i32);
            let c = p.at.as_coeffs().map(|v| v as f32);
            let (left, top) = (p.own.x0 as f32 + from, p.own.y0 as f32);
            let to = |q: Spot| (c[0] * (q.0 + left) + c[2] * (q.1 + top) + c[4], c[1] * (q.0 + left) + c[3] * (q.1 + top) + c[5]);
            let all: Vec<(Spot, Spot, f32)> = bolt(seed, short, h * 0.72).into_iter().map(|(a, b, t)| (to(a), to(b), t)).collect();
            let halo = short * scale * 0.03;
            let mut light = Small { w: (map.width() as usize).div_ceil(4), h: (map.height() as usize).div_ceil(4), k: 4, px: vec![] };
            light.px = (0..light.w * light.h).map(|i| {
                let (u, v) = s.inner(i % light.w * 4 + 2, i / light.w * 4 + 2);
                [0.42 * (-((u - from) / (w * 0.8)).powi(2)).exp() * smooth(h * 1.3, 0.0, v), 0.0, 0.0, 0.0]
            }).collect();
            let mut core = vec![0.0f32; s.w * s.h];
            for (a, b, t) in &all {
                let far = |x: f32, y: f32| {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let f = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                    (x - a.0 - dx * f).hypot(y - a.1 - dy * f)
                };
                let span = |a: f32, b: f32, more: f32, step: f32, most: usize| ((a.min(b) - more).max(0.0) / step) as usize..((((a.max(b) + more).max(0.0) / step) as usize) + 1).min(most);
                for y in span(a.1, b.1, halo * 5.0, 4.0, light.h) {
                    for x in span(a.0, b.0, halo * 5.0, 4.0, light.w) {
                        let l = 0.6 * t.sqrt() * (-far(x as f32 * 4.0 + 2.0, y as f32 * 4.0 + 2.0) / halo).exp();
                        let o = &mut light.px[y * light.w + x];
                        o[1] = o[1].max(l);
                    }
                }
                let wide = short * scale * 0.0045 * t;
                for y in span(a.1, b.1, wide + 2.0, 1.0, s.h) {
                    for x in span(a.0, b.0, wide + 2.0, 1.0, s.w) {
                        let l = smooth(wide + 1.0, (wide - 0.5).max(0.0), far(x as f32 + 0.5, y as f32 + 0.5));
                        core[y * s.w + x] = core[y * s.w + x].max(l);
                    }
                }
            }
            over(map, s, |x, y, px| {
                let l = light.at(x as f32 + 0.5, y as f32 + 0.5);
                screened(px, ink.map(|c| (c * (l[0] + l[1]) + core[y * s.w + x]) * k), x, y)
            });
        }
        _ => {}
    }
}
