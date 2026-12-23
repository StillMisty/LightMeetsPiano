//! Locate the 3 x 5 instrument by its bright circular and diamond outlines.
//! No assumption about the position of the keyboard in the client rectangle.
#[derive(Clone, Copy, Debug)]
struct Mark {
    x: f64,
    y: f64,
    d: f64,
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    v[v.len() / 2]
}

// A connected outline has a square bounding box, a hollow center and
// substantial support in every quadrant. Small print and scenery are rejected.
fn marks(w: usize, h: usize, buf: &[u8], threshold: u8) -> Vec<Mark> {
    let mut lit: Vec<u8> = buf
        .chunks_exact(4)
        .map(|p| {
            let (b, g, r) = (p[0], p[1], p[2]);
            (r >= threshold
                && g >= threshold - 24
                && b >= threshold - 65
                && r.saturating_add(15) >= b
                && r.abs_diff(g) < 62
                && g.abs_diff(b) < 76) as u8
        })
        .collect();
    // Skip a dense mask before the flood fill, particularly on the dim passes
    // where a whole patch of terrain can otherwise form one huge component.
    let bright = lit.iter().step_by(17).filter(|&&v| v != 0).count();
    let limit = if threshold < 200 {
        lit.len() / (17 * 5)
    } else {
        lit.len() / 25
    };
    if bright < 8 || bright > limit {
        return vec![];
    }
    let mut result = vec![];
    let mut work = Vec::with_capacity(1024);
    let min = (w.min(h) / 64).max(12);
    let max = (w / 5).min(h / 3);
    for i in 0..lit.len() {
        if lit[i] == 0 {
            continue;
        }
        lit[i] = 0;
        work.clear();
        work.push(i);
        let (mut l, mut r, mut t, mut b) = (i % w, i % w, i / w, i / w);
        let mut at = 0;
        while at < work.len() {
            let idx = work[at];
            at += 1;
            let (x, y) = (idx % w, idx / w);
            l = l.min(x);
            r = r.max(x);
            t = t.min(y);
            b = b.max(y);
            for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let j = yy * w + xx;
                    if lit[j] != 0 {
                        lit[j] = 0;
                        work.push(j)
                    }
                }
            }
        }
        let (a, bh) = (r - l + 1, b - t + 1);
        if a < min
            || a > max
            || a.abs_diff(bh) * 6 > a
            || work.len() < a * 2
            || work.len() > a * bh * 45 / 100
        {
            continue;
        }
        let x = (l + r + 1) as f64 / 2.;
        let y = (t + b + 1) as f64 / 2.;
        let mut sectors = 0u16;
        let mut support = 0;
        for &j in &work {
            let u = ((j % w) as f64 + 0.5 - x) * 2. / a as f64;
            let v = ((j / w) as f64 + 0.5 - y) * 2. / bh as f64;
            let radius = u * u + v * v;
            if (0.72..1.19).contains(&radius) || ((u.abs() + v.abs()) - 1.).abs() < 0.14 {
                support += 1;
                let angle = (v.atan2(u) + std::f64::consts::PI) * 8. / std::f64::consts::PI;
                sectors |= 1 << (angle as u32 % 16);
            }
        }
        if sectors.count_ones() >= 15 && support * 10 >= work.len() * 7 {
            result.push(Mark {
                x,
                y,
                d: (a + bh) as f64 / 2.,
            });
            if result.len() > 160 {
                return vec![];
            }
        }
    }
    result
}

#[derive(Clone, Copy)]
struct Axis {
    first: f64,
    step: f64,
}
fn fit_axis(values: &[f64], n: usize, d: f64) -> Option<Axis> {
    let mut best = None;
    let mut best_score = 0;
    let tolerance = (d * 0.08).max(2.);
    for &a in values {
        for &last in values {
            let step = (last - a) / (n - 1) as f64;
            if step < d * 1.12 || step > d * 7.0 {
                continue;
            }
            let mut bins = [0usize; 5];
            let mut sums = [0.; 5];
            for &v in values {
                let k = ((v - a) / step).round();
                if k < 0. || k >= n as f64 || (v - a - k * step).abs() > tolerance {
                    continue;
                }
                bins[k as usize] += 1;
                sums[k as usize] += v
            }
            if bins[..n].contains(&0) {
                continue;
            }
            let score: usize = bins[..n].iter().map(|&v| v.min(15 / n)).sum();
            if score <= best_score {
                continue;
            }
            let mut mid = 0.;
            let mut slope = 0.;
            let mut divisor = 0.;
            let center = (n - 1) as f64 / 2.;
            for k in 0..n {
                let v = sums[k] / bins[k] as f64;
                mid += v;
                slope += v * (k as f64 - center);
                divisor += (k as f64 - center).powi(2);
            }
            let step = slope / divisor;
            best = Some(Axis {
                first: mid / n as f64 - center * step,
                step,
            });
            best_score = score;
        }
    }
    best
}

fn fit(m: &[Mark], w: usize, h: usize) -> Option<[f64; 6]> {
    if m.len() < 10 {
        return None;
    }
    let d = median(&mut m.iter().map(|p| p.d).collect::<Vec<_>>());
    let candidates: Vec<_> = m
        .iter()
        .filter(|v| v.d >= d * 0.62 && v.d <= d * 1.6)
        .collect();
    let ax = fit_axis(&candidates.iter().map(|p| p.x).collect::<Vec<_>>(), 5, d)?;
    let ay = fit_axis(&candidates.iter().map(|p| p.y).collect::<Vec<_>>(), 3, d)?;
    if !(0.53..1.9).contains(&(ax.step / ay.step)) {
        return None;
    }
    let mut widths = vec![];
    let mut cols = [0; 5];
    let mut rows = [0; 3];
    for i in 0..15 {
        let x = ax.first + ax.step * (i % 5) as f64;
        let y = ay.first + ay.step * (i / 5) as f64;
        if let Some(p) = candidates
            .iter()
            .find(|p| (p.x - x).abs() < d * 0.09 && (p.y - y).abs() < d * 0.09)
        {
            // The three octave markers have an additional outer diamond.
            let fraction = if i % 7 == 0 {
                0.865
            } else if i % 2 == 0 {
                0.61
            } else {
                0.75
            };
            widths.push(p.d / fraction);
            cols[i % 5] += 1;
            rows[i / 5] += 1
        }
    }
    if widths.len() < 10 || cols.contains(&0) || rows.iter().any(|&v| v < 2) {
        return None;
    }
    let width = median(&mut widths);
    if widths
        .iter()
        .filter(|v| (**v - width).abs() < width * 0.14)
        .count()
        < 9
    {
        return None;
    }
    if width > ax.step * 0.95 || width > ay.step || width < ax.step * 0.16 {
        return None;
    }
    let (w, h) = (w as f64, h as f64);
    let (x, y) = (ax.first + 4. * ax.step, ay.first + 2. * ay.step);
    if ax.first < width * 0.38
        || ay.first < width * 0.38
        || x + width * 0.38 > w
        || y + width * 0.38 > h
    {
        return None;
    }
    Some([
        ax.first / w,
        ay.first / h,
        x / w,
        y / h,
        width / w,
        width * 0.91 / h,
    ])
}
pub fn detect(width: usize, height: usize, bgra: &[u8]) -> Option<[f64; 6]> {
    if width < 200 || height < 120 || width.checked_mul(height)?.checked_mul(4)? != bgra.len() {
        return None;
    }
    // Thin outlines lose brightness against dark backgrounds when Windows
    // scales the game. Keep the same shape and grid checks for every pass.
    let thresholds: &[u8] = if width.min(height) <= 600 {
        &[165, 140, 125, 205, 224]
    } else {
        &[165, 205, 224]
    };
    for &t in thresholds {
        let m = marks(width, height, bgra, t);
        if let Some(result) = fit(&m, width, height) {
            return Some(result);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_blank_or_bad_frames() {
        for value in [0, 255] {
            assert_eq!(detect(400, 280, &vec![value; 400 * 280 * 4]), None);
        }
        assert_eq!(detect(2560, 1316, &[255; 256]), None);
    }
    fn offset_grid() -> (usize, usize, Vec<u8>) {
        let (w, h) = (1170usize, 700usize);
        let mut buf = vec![0; w * h * 4];
        for k in 0..15 {
            if k == 0 || k == 3 {
                continue;
            }
            let cx = 125 + 193 * (k % 5);
            let cy = 145 + 180 * (k / 5);
            for y in cy - 40..=cy + 40 {
                for x in cx - 40..=cx + 40 {
                    let dx = (x as f64 - cx as f64).abs();
                    let dy = (y as f64 - cy as f64).abs();
                    let ring = k % 2 == 0 && (dx.hypot(dy) - 24.).abs() < 1.35;
                    let diamond = (dx + dy - if k % 7 == 0 { 34. } else { 29. }).abs() < 1.35;
                    if ring || ((k % 2 == 1 || k % 7 == 0) && diamond) {
                        let p = (y * w + x) * 4;
                        buf[p..p + 4].copy_from_slice(&[212, 241, 249, 0]);
                    }
                }
            }
        }
        (w, h, buf)
    }

    #[test]
    fn recognizes_offset_grid_despite_two_hidden_keys() {
        let (w, h, buf) = offset_grid();
        let r = detect(w, h, &buf).unwrap();
        for (index, target) in [125., 145., 897., 505.].iter().enumerate() {
            let value = r[index] * if index % 2 == 0 { w as f64 } else { h as f64 };
            assert!((value - target).abs() < 1.);
        }
        assert!((r[4] * w as f64 - 82.).abs() < 4.);
    }

    #[test]
    fn recognizes_dim_outlines_in_a_small_client() {
        let (w, h, buf) = offset_grid();
        // Sample a half-size client, with the brightest edge below 140.
        let mut small = Vec::with_capacity(w * h);
        for row in buf.chunks_exact(w * 4).step_by(2) {
            for p in row.chunks_exact(4).step_by(2) {
                small.extend(p.iter().map(|&v| (u16::from(v) * 55 / 100) as u8));
            }
        }
        let r = detect(w / 2, h / 2, &small).unwrap();
        for (index, target) in [125., 145., 897., 505.].iter().enumerate() {
            let value = r[index] * if index % 2 == 0 { w as f64 } else { h as f64 };
            assert!((value - target).abs() < 2.);
        }
    }
}
