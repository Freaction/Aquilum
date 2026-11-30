use masonry::kurbo::{BezPath, CubicBez, Point};

pub(super) fn spline(points: &[Point], across: bool) -> Vec<CubicBez> {
    let flip = |p: Point| if across { Point::new(p.y, p.x) } else { p };
    let p: Vec<Point> = points.iter().map(|&q| flip(q)).collect();
    let n = p.len();
    if n < 2 {
        return Vec::new();
    }
    let slope: Vec<f64> = p.windows(2).map(|w| if w[1].x == w[0].x { 0.0 } else { (w[1].y - w[0].y) / (w[1].x - w[0].x) }).collect();
    let mut t: Vec<f64> = (0..n)
        .map(|i| match i {
            0 => slope[0],
            i if i == n - 1 => slope[n - 2],
            i if slope[i - 1] * slope[i] <= 0.0 => 0.0,
            i => (slope[i - 1] + slope[i]) / 2.0,
        })
        .collect();
    for i in 0..n - 1 {
        if slope[i] == 0.0 {
            (t[i], t[i + 1]) = (0.0, 0.0);
            continue;
        }
        let (a, b) = (t[i] / slope[i], t[i + 1] / slope[i]);
        let s = a * a + b * b;
        if s > 9.0 {
            let k = 3.0 / s.sqrt();
            (t[i], t[i + 1]) = (k * a * slope[i], k * b * slope[i]);
        }
    }
    p.windows(2)
        .enumerate()
        .map(|(i, w)| {
            let third = (w[1].x - w[0].x) / 3.0;
            let (c1, c2) = (Point::new(w[0].x + third, w[0].y + t[i] * third), Point::new(w[1].x - third, w[1].y - t[i + 1] * third));
            CubicBez::new(flip(w[0]), flip(c1), flip(c2), flip(w[1]))
        })
        .collect()
}

pub(super) fn joined(curves: &[CubicBez]) -> BezPath {
    let mut path = BezPath::new();
    for (i, c) in curves.iter().enumerate() {
        if i == 0 {
            path.move_to(c.p0);
        }
        path.curve_to(c.p1, c.p2, c.p3);
    }
    path
}

#[cfg(test)]
mod tests {
    use masonry::kurbo::{ParamCurve, Point};

    use super::spline;

    #[test]
    fn the_curve_never_leaves_the_span_of_its_two_points() {
        let points = [(0.0, 10.0), (10.0, 40.0), (20.0, 38.0), (30.0, 0.0), (40.0, 0.0), (50.0, 25.0)].map(Point::from);
        for across in [false, true] {
            let points = points.map(|p| if across { Point::new(p.y, p.x) } else { p });
            for (curve, pair) in spline(&points, across).iter().zip(points.windows(2)) {
                let key = |p: Point| if across { p.x } else { p.y };
                let (lo, hi) = (key(pair[0]).min(key(pair[1])), key(pair[0]).max(key(pair[1])));
                for k in 0..=20 {
                    let v = key(curve.eval(f64::from(k) / 20.0));
                    assert!(v >= lo - 1e-9 && v <= hi + 1e-9, "{v} вне [{lo}, {hi}] (across: {across})");
                }
            }
        }
    }

    #[test]
    fn fewer_than_two_points_give_no_curve_and_a_flat_run_stays_flat() {
        assert!(spline(&[], false).is_empty());
        assert!(spline(&[Point::new(1.0, 1.0)], false).is_empty());
        let flat = spline(&[(0.0, 5.0), (10.0, 5.0), (20.0, 5.0)].map(Point::from), false);
        assert!(flat.iter().all(|c| [c.p0, c.p1, c.p2, c.p3].iter().all(|p| p.y == 5.0)));
    }
}
