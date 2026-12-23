//! Where two lines meet. Follows `intsect.cpp`.

/// Shortens the line (x1, y1)-(x2, y2) to stop just before it crosses the other one. `inside` says
/// which side of the other line is solid: 1 or -1, or 0 to stop at it from both sides.
pub fn setback(x1: i32, y1: i32, x2: &mut i32, y2: &mut i32, p1: (i32, i32), p2: (i32, i32), inside: i32) -> bool {
    let ((mut xp1, mut yp1), (mut xp2, mut yp2)) = (p1, p2);

    // x(y2-y1) + y(x1-x2) - x1*y2 + x2*y1 = 0
    let a1 = y2.wrapping_sub(y1);
    let b1 = x1.wrapping_sub(*x2);
    let c1 = x2.wrapping_mul(y1).wrapping_sub(x1.wrapping_mul(*y2));

    if yp1 < yp2 || (yp1 == yp2 && xp1 > xp2) {
        std::mem::swap(&mut xp1, &mut xp2);
        std::mem::swap(&mut yp1, &mut yp2);
    }

    let side = |x: i32, y: i32, a: i32, b: i32, c: i32| x.wrapping_mul(a).wrapping_add(y.wrapping_mul(b)).wrapping_add(c);
    let r1 = side(xp1, yp1, a1, b1, c1);
    let r2 = side(xp2, yp2, a1, b1, c1);
    if !((r1 ^ r2) <= 0 || r1 == 0 || r2 == 0) {
        return false;
    }

    let a2 = yp2.wrapping_sub(yp1);
    let b2 = xp1.wrapping_sub(xp2);
    let c2 = xp2.wrapping_mul(yp1).wrapping_sub(xp1.wrapping_mul(yp2));
    let r1 = side(x1, y1, a2, b2, c2);
    let r2 = side(*x2, *y2, a2, b2, c2);
    if !((r1 ^ r2) <= 0 || r1 == 0 || r2 == 0) {
        return false;
    }
    let from_outside = if xp1 < xp2 { (r2 ^ inside) > 0 } else { (r2 ^ inside) < 0 };
    if !(from_outside || inside == 0 || r2 == 0) {
        return false;
    }

    let ae = a1.wrapping_mul(b2);
    let bd = b1.wrapping_mul(a2);
    if ae == bd {
        return false;
    }
    *x2 = b1.wrapping_mul(c2).wrapping_sub(b2.wrapping_mul(c1)).wrapping_div(ae.wrapping_sub(bd));
    *y2 = a1.wrapping_mul(c2).wrapping_sub(a2.wrapping_mul(c1)).wrapping_div(bd.wrapping_sub(ae));
    // Stay one pixel away from the line.
    *y2 -= (*y2 - y1).signum();
    *x2 -= (*x2 - x1).signum();

    if inside != 0 {
        let r1 = side(x1, y1, a2, b2, c2);
        let r2 = side(*x2, *y2, a2, b2, c2);
        if r2 != 0 && (r1 ^ r2) < 0 {
            *x2 = x1;
            *y2 = y1;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_before_a_floor() {
        let (mut x2, mut y2) = (50, 120);
        assert!(setback(50, 80, &mut x2, &mut y2, (0, 100), (200, 100), 0));
        assert_eq!((x2, y2), (50, 99));
        let (mut x2, mut y2) = (50, 90);
        assert!(!setback(50, 80, &mut x2, &mut y2, (0, 100), (200, 100), 0));
        assert_eq!((x2, y2), (50, 90));
    }
}
