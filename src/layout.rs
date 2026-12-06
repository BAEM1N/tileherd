use crate::config::Layout;
use windows_sys::Win32::Foundation::RECT;

/// 화면 대비 비율로 적은 칸 [x, y, w, h]
type Frac = [f64; 4];

/// `n`개 창에 맞춘 자동 분할. 위쪽 줄에 창을 하나씩 더 둔다.
fn auto_fracs(n: usize, portrait: bool) -> Vec<Frac> {
    let n = n.max(1);
    let lines = match n {
        0..=3 => 1,
        4..=8 => 2,
        9..=15 => 3,
        _ => 4,
    };
    let base = n / lines;
    let extra = n % lines;
    let mut out = Vec::with_capacity(n);
    for line in 0..lines {
        let count = base + usize::from(line < extra);
        for i in 0..count {
            let (a, b) = (i as f64 / count as f64, line as f64 / lines as f64);
            let (wa, wb) = (1.0 / count as f64, 1.0 / lines as f64);
            out.push(if portrait { [b, a, wb, wa] } else { [a, b, wa, wb] });
        }
    }
    out
}

fn grid_fracs(cols: usize, rows: usize) -> Vec<Frac> {
    let (cols, rows) = (cols.max(1), rows.max(1));
    let mut out = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        for c in 0..cols {
            out.push([
                c as f64 / cols as f64,
                r as f64 / rows as f64,
                1.0 / cols as f64,
                1.0 / rows as f64,
            ]);
        }
    }
    out
}

/// 작업 영역 `work`를 레이아웃대로 나눈 칸들. `n`은 자동 레이아웃의 창 개수.
pub fn zones(layout: &Layout, work: RECT, n: usize, gap: i32) -> Vec<RECT> {
    let w = (work.right - work.left) as f64;
    let h = (work.bottom - work.top) as f64;
    let fracs = if layout.auto {
        auto_fracs(n, h > w)
    } else if let Some(z) = &layout.zones {
        z.clone()
    } else if let Some([c, r]) = layout.grid {
        grid_fracs(c, r)
    } else {
        auto_fracs(n, h > w)
    };
    let half = gap / 2;
    // 바깥 간격은 gap, 칸 사이 간격도 gap이 되도록 양쪽에서 gap/2씩 줄인다.
    let inner = RECT {
        left: work.left + half,
        top: work.top + half,
        right: work.right - (gap - half),
        bottom: work.bottom - (gap - half),
    };
    let iw = (inner.right - inner.left) as f64;
    let ih = (inner.bottom - inner.top) as f64;
    fracs
        .iter()
        .map(|f| {
            let l = inner.left + (f[0] * iw).round() as i32;
            let t = inner.top + (f[1] * ih).round() as i32;
            let r = inner.left + ((f[0] + f[2]) * iw).round() as i32;
            let b = inner.top + ((f[1] + f[3]) * ih).round() as i32;
            RECT { left: l + half, top: t + half, right: r - (gap - half), bottom: b - (gap - half) }
        })
        .collect()
}

/// 고정 칸 요청(`pins[i] = Some(칸)`)을 먼저 채우고 나머지를 순서대로 배정한다.
/// 칸보다 창이 많으면 처음 칸부터 다시 겹쳐 쓴다.
pub fn assign(pins: &[Option<usize>], zone_count: usize) -> Vec<usize> {
    let k = zone_count.max(1);
    let mut taken = vec![false; k];
    let mut out = vec![usize::MAX; pins.len()];
    for (i, p) in pins.iter().enumerate() {
        if let Some(z) = p {
            if *z < k && !taken[*z] {
                taken[*z] = true;
                out[i] = *z;
            }
        }
    }
    let mut free = (0..k).filter(|z| !taken[*z]).collect::<Vec<_>>().into_iter();
    let mut wrap = 0;
    for slot in out.iter_mut() {
        if *slot == usize::MAX {
            *slot = free.next().unwrap_or_else(|| {
                let z = wrap % k;
                wrap += 1;
                z
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> RECT {
        RECT { left: 0, top: 0, right: 1920, bottom: 1080 }
    }

    #[test]
    fn auto_fills_screen_without_overlap() {
        let auto = Layout { name: "자동".into(), auto: true, ..Default::default() };
        for n in 1..=12 {
            let z = zones(&auto, work(), n, 0);
            assert_eq!(z.len(), n);
            let area: i64 = z.iter().map(|r| ((r.right - r.left) as i64) * ((r.bottom - r.top) as i64)).sum();
            assert_eq!(area, 1920 * 1080, "n={n}");
        }
        // 5개면 위 3칸, 아래 2칸
        let z = zones(&auto, work(), 5, 0);
        assert_eq!(z[0].bottom, 540);
        assert_eq!(z[3].right - z[3].left, 960);
    }

    #[test]
    fn gap_is_even() {
        let g = Layout { name: "g".into(), grid: Some([2, 1]), ..Default::default() };
        let z = zones(&g, work(), 2, 8);
        assert_eq!(z[0].left, 8);
        assert_eq!(z[1].left - z[0].right, 8);
        assert_eq!(1920 - z[1].right, 8);
    }

    #[test]
    fn pins_first_then_fill_then_wrap() {
        assert_eq!(assign(&[None, Some(0), None], 3), vec![1, 0, 2]);
        assert_eq!(assign(&[None, None, None, None], 2), vec![0, 1, 0, 1]);
    }
}
