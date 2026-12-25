//! Clean, editorial Brave-style atmospheric wallpapers rendered in pure Rust.
//! Smooth natural dusk mountains, mists, canyons, horizons, and matte gradients (zero neon/pixel-slop).

type Rgb = [f32; 3];

pub const NAMES: [&str; 6] = ["Senja Pegunungan", "Kabut Pagi", "Nordik", "Ngarai", "Samudra Malam", "Minimal"];

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

fn noise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (xi as i32, yi as i32);
    let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * ux;
    let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * ux;
    a + (b - a) * uy
}

fn fbm(mut x: f32, mut y: f32, octaves: u32) -> f32 {
    let (mut sum, mut amp) = (0.0, 0.5);
    for _ in 0..octaves {
        sum += noise(x, y) * amp;
        (x, y) = (x * 1.6 - y * 1.2 + 7.3, x * 1.2 + y * 1.6 + 3.1);
        amp *= 0.5;
    }
    sum
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hex(c: u32) -> Rgb {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn add(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn ramp(stops: &[u32], t: f32) -> Rgb {
    let p = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let i = (p as usize).min(stops.len() - 2);
    mix(hex(stops[i]), hex(stops[i + 1]), p - i as f32)
}

fn stars(x: f32, y: f32, density: f32) -> f32 {
    let (gx, gy) = (x * 95.0, y * 95.0);
    let (i, j) = (gx.floor() as i32, gy.floor() as i32);
    if hash(i, j) > density {
        return 0.0;
    }
    let (cx, cy) = (0.2 + 0.6 * hash(i + 91, j), 0.2 + 0.6 * hash(i, j + 57));
    let d = ((gx - i as f32 - cx).powi(2) + (gy - j as f32 - cy).powi(2)).sqrt();
    smooth(0.11, 0.0, d) * (0.30 + 0.70 * hash(i + 13, j + 29))
}

fn ridge(x: f32, seed: f32, base: f32, amp: f32, scale: f32) -> f32 {
    base - amp * fbm(x * scale + seed, seed * 1.7, 5)
}

pub fn phase(hour: u16) -> usize {
    match hour {
        5..=9 => 0,
        10..=15 => 1,
        16..=18 => 2,
        _ => 3,
    }
}

const DUSK_SKY: [[u32; 5]; 4] = [
    // Dawn: soft slate-blue to subtle peach mist
    [0x1a2234, 0x2d3a54, 0x4f5a75, 0x8f747b, 0xc89a87],
    // Day: clean calm alpine blue
    [0x1b3454, 0x2c4f78, 0x4b749c, 0x7b9eb8, 0xb2c7d4],
    // Golden dusk (classic Brave photography palette: deep indigo -> warm amber horizon)
    [0x141728, 0x24233d, 0x4b3352, 0x944b52, 0xd97952],
    // Calm midnight twilight
    [0x10131e, 0x191f30, 0x262d42, 0x3b3d54, 0x625060],
];

/// Scene 0 — Dusk Ridge: serene layered photographic mountain silhouettes at dusk,
/// shifting gently with time of day (`phase`) and subtle horizon warmth (`heat`).
fn dusk_ridge(x: f32, y: f32, ar: f32, heat: f32, phase: usize) -> Rgb {
    let mut c = ramp(&DUSK_SKY[phase.min(3)], (y / 0.84).powf(1.2));

    // Soft atmospheric clouds
    let cloud = fbm(x * 1.4 + 2.0, y * 5.5 + 1.0, 4);
    let cloud_mask = smooth(0.48, 0.78, cloud) * smooth(0.08, 0.35, y) * smooth(0.75, 0.45, y);
    let cloud_col = mix(hex(0x4b536b), hex(0xe39674), 0.25 + 0.35 * heat);
    c = mix(c, cloud_col, cloud_mask * 0.28);

    // Subtle stars in night/dusk sky
    let star_vis = [0.25, 0.0, 0.35, 0.75][phase.min(3)];
    c = add(c, [0.95, 0.96, 1.0], stars(x, y, 0.12) * smooth(0.55, 0.05, y) * star_vis);

    // Warm subtle sun/horizon glow near right horizon
    let sx = ar * 0.68;
    let sun_d = ((x - sx) * 0.9).hypot((y - 0.68) * 1.7);
    let glow_col = mix(hex(0xd97555), hex(0xfb643b), heat * 0.65);
    c = add(c, glow_col, (-sun_d * 2.8).exp() * (0.20 + 0.16 * heat));

    // Four smooth layered atmospheric mountain ridges with valley haze
    let layers: [(f32, f32, f32, f32, u32, u32); 4] = [
        (8.0, 0.66, 0.17, 1.6, 0x2c3045, 0x222536),
        (19.0, 0.74, 0.15, 2.1, 0x212433, 0x191b26),
        (33.0, 0.82, 0.13, 2.7, 0x181a24, 0x12141b),
        (51.0, 0.90, 0.10, 3.5, 0x111218, 0x0c0d11),
    ];
    for (seed, base, amp, scale, top_c, bot_c) in layers {
        let r = ridge(x, seed, base, amp, scale);
        if y > r {
            let t = smooth(r, (r + 0.22).min(1.0), y);
            c = mix(hex(top_c), hex(bot_c), t);
            // Soft atmospheric valley fog along ridge crest
            let fog = smooth(0.035, 0.0, y - r) * 0.14;
            c = mix(c, hex(0x6e738c), fog);
        }
    }

    // Subtle dark top scrim so top-left Brave stats & top-right clock stay razor-readable
    let top_scrim = smooth(0.32, 0.0, y) * 0.28;
    c = mix(c, hex(0x0c0d11), top_scrim);
    let bot_scrim = smooth(0.84, 1.0, y) * 0.22;
    mix(c, hex(0x0a0b0e), bot_scrim)
}

/// Scene 1 — Morning Mist: soft understated slate-blue misty highlands.
fn morning_mist(x: f32, y: f32, _ar: f32) -> Rgb {
    let mut c = ramp(&[0x161d29, 0x243144, 0x3b4d63, 0x5d7288, 0x8fa3b5], (y / 0.85).powf(1.15));
    for (seed, base, amp, scale, col) in [
        (5.0, 0.60, 0.16, 1.5, 0x334356),
        (17.0, 0.70, 0.15, 2.0, 0x253242),
        (31.0, 0.80, 0.12, 2.7, 0x1a2330),
        (47.0, 0.89, 0.09, 3.4, 0x121821),
    ] {
        let r = ridge(x, seed, base, amp, scale);
        if y > r {
            let haze = smooth(0.06, 0.0, y - r) * 0.24;
            c = mix(hex(col), hex(0x9fb2c2), haze);
        }
    }
    mix(c, hex(0x0d1117), smooth(0.28, 0.0, y) * 0.30)
}

/// Scene 2 — Nordic: serene deep-navy northern sky over dark still fjord.
fn nordic(x: f32, y: f32, _ar: f32) -> Rgb {
    let shore = 0.74;
    let water = y > shore;
    let ripple = if water { (noise(x * 14.0, (y - shore) * 140.0) - 0.5) * 0.025 } else { 0.0 };
    let (sx, sy) = if water { (x + ripple, shore - (y - shore) * 1.6) } else { (x, y) };
    let mut c = ramp(&[0x0c111d, 0x131d30, 0x1c2e45, 0x244257], sy / shore);
    c = add(c, [0.9, 0.95, 1.0], stars(sx, sy, 0.16) * if water { 0.15 } else { 0.75 });
    for (k, seed, col_a, col_b) in [(0.34, 3.0, 0x38b2ac, 0x4c51bf), (0.44, 11.0, 0x4fd1c5, 0x3182ce)] {
        let band = k + (fbm(sx * 1.2 + seed, seed, 4) - 0.47) * 0.42;
        let h = band - sy;
        let rays = 0.5 + 0.5 * noise(sx * 22.0 + h * 2.0 + seed, seed);
        let body = smooth(-0.02, 0.03, h) * (-h.max(0.0) * 7.0).exp();
        c = add(c, mix(hex(col_a), hex(col_b), smooth(0.0, 0.25, h)), body * rays * 0.48);
    }
    let far = ridge(sx, 21.0, 0.76, 0.26, 2.0);
    if sy > far {
        c = mix(hex(0x131d2b), hex(0x0c121b), smooth(far, 0.9, sy));
    }
    if water {
        c = mix(c, hex(0x0a0f18), 0.42 + 0.28 * smooth(shore, 1.0, y));
    }
    c
}

/// Scene 3 — Canyon: warm Brave sunset over layered red-rock desert mesas.
fn canyon(x: f32, y: f32, ar: f32) -> Rgb {
    let mut c = ramp(&[0x1a1528, 0x34213d, 0x6b3248, 0xb84c45, 0xe8834a], (y / 0.78).powf(1.2));
    let sx = ar * 0.62;
    let glow = (-((x - sx) * 0.9).hypot((y - 0.62) * 1.5) * 2.4).exp();
    c = add(c, hex(0xff9c66), glow * 0.32);
    for (seed, base, amp, scale, col) in [
        (6.0, 0.65, 0.14, 1.8, 0x4a2636),
        (18.0, 0.74, 0.13, 2.3, 0x331a28),
        (34.0, 0.83, 0.11, 3.0, 0x21121c),
        (52.0, 0.91, 0.08, 4.0, 0x140b12),
    ] {
        let r = ridge(x, seed, base, amp, scale);
        if y > r {
            c = mix(hex(col), hex(0x0e080d), smooth(r, 1.0, y) * 0.45);
        }
    }
    mix(c, hex(0x100c14), smooth(0.28, 0.0, y) * 0.30)
}

/// Scene 4 — Midnight Ocean: calm moonlit dark sea horizon.
fn midnight_ocean(x: f32, y: f32, ar: f32) -> Rgb {
    let mut c = ramp(&[0x0f1420, 0x1a2438, 0x2b3c57, 0x485e7a], y / 0.64);
    c = add(c, [0.95, 0.97, 1.0], stars(x, y, 0.12) * smooth(0.42, 0.0, y) * 0.7);
    let (mx, my) = (ar * 0.68, 0.30);
    let d = (x - mx).hypot(y - my);
    c = add(c, hex(0xa9c3de), (-d * 5.5).exp() * 0.32);
    c = mix(c, hex(0xe8eff7), smooth(0.088, 0.084, d) * 0.92);
    let horizon = 0.62;
    if y > horizon {
        let t = smooth(horizon, 1.0, y);
        c = mix(hex(0x1c2b40), hex(0x0d131d), t);
        let shimmer = smooth(0.14, 0.0, (x - mx).abs() * (1.2 - t * 0.4)) * smooth(0.52, 0.78, noise(x * 28.0, y * 130.0));
        c = add(c, hex(0xc9dced), shimmer * 0.35);
    }
    c
}

/// Scene 5 — Minimal: ultra-clean calm matte dark charcoal gradient (distraction-free Brave minimal).
fn minimal(x: f32, y: f32, ar: f32) -> Rgb {
    let mut c = ramp(&[0x15171c, 0x1b1d24, 0x22252e], (y * 0.8 + (x / ar) * 0.2).clamp(0.0, 1.0));
    let subtle = (-((x / ar - 0.18).hypot(y - 0.15)) * 1.9).exp();
    c = add(c, hex(0x3a3242), subtle * 0.16);
    c
}

/// Paint a scene into 0x00RRGGBB pixels across CPU threads.
pub fn render(scene: usize, heat: f32, phase: usize, w: usize, h: usize) -> Vec<u32> {
    let still = [morning_mist, morning_mist, nordic, canyon, midnight_ocean, minimal][scene.min(NAMES.len() - 1)];
    let f = move |x: f32, y: f32, ar: f32| if scene == 0 { dusk_ridge(x, y, ar, heat, phase) } else { still(x, y, ar) };
    let mut px = vec![0u32; w * h];
    if px.is_empty() {
        return px;
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    let rows = h.div_ceil(threads);
    let (k, ar) = (1.0 / h as f32, w as f32 / h as f32);
    std::thread::scope(|s| {
        for (n, part) in px.chunks_mut(rows * w).enumerate() {
            s.spawn(move || {
                for (i, p) in part.iter_mut().enumerate() {
                    let (x, y) = (i % w, n * rows + i / w);
                    let c = f(x as f32 * k, y as f32 * k, ar);
                    let d = hash(x as i32, y as i32) - 0.5;
                    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5 + d).clamp(0.0, 255.0) as u32;
                    *p = b(c[0]) << 16 | b(c[1]) << 8 | b(c[2]);
                }
            });
        }
    });
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semua_adegan_bisa_dilukis() {
        for i in 0..NAMES.len() {
            for (w, h) in [(1, 1), (64, 40), (7, 300)] {
                let p = render(i, 0.5, 3, w, h);
                assert_eq!(p.len(), w * h);
            }
            let p = render(i, 0.5, 3, 160, 90);
            assert!(p.iter().any(|c| *c != p[0]), "{} polos", NAMES[i]);
        }
        assert!(render(0, 0.5, 3, 0, 0).is_empty());
        let k = render(0, 0.0, 3, 160, 90);
        assert!(k != render(0, 1.0, 3, 160, 90) && k != render(0, 0.0, phase(12), 160, 90));
    }

    #[test]
    fn pratinjau() {
        let Some(dir) = std::env::var_os("LEVSER_PREVIEW").or_else(|| std::env::var_os("MADIFY_PRATINJAU")) else { return };
        let (w, h) = (960usize, 540usize);
        for (i, name) in NAMES.iter().enumerate() {
            let t = std::time::Instant::now();
            let px = render(i, 0.5, 2, w, h);
            println!("{name}: {:?}", t.elapsed());
            let mut b = b"BM".to_vec();
            b.extend(((54 + w * h * 4) as u32).to_le_bytes());
            b.extend([0; 4]);
            b.extend(54u32.to_le_bytes());
            b.extend(40u32.to_le_bytes());
            b.extend((w as i32).to_le_bytes());
            b.extend((-(h as i32)).to_le_bytes());
            b.extend([1, 0, 32, 0]);
            b.extend([0; 24]);
            px.iter().for_each(|p| b.extend(p.to_le_bytes()));
            std::fs::write(std::path::Path::new(&dir).join(format!("levser-scene-{i}.bmp")), b).unwrap();
        }
    }
}
