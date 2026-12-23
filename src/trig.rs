//! The engine's whole-degree trigonometry and its random numbers.
//!
//! The tables are those inside the ABUSE.EXE of 1996. The source that was released later has other
//! ones, and with those the original's own demos go wrong after the first step.

use std::sync::OnceLock;

struct Tables {
    /// Sines in 16.16 fixed point.
    sin: [i32; 360],
    atan: [i32; TBS as usize],
    random: [u16; 1024],
}

const TBS: i32 = 1662;

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut t = Tables { sin: [0; 360], atan: [0; TBS as usize], random: [0; 1024] };
        for (i, s) in t.sin.iter_mut().enumerate() {
            *s = (65536.0 * (std::f64::consts::PI * i as f64 / 180.0).sin()) as i32;
        }
        (t.sin[30], t.sin[270], t.sin[330]) = (32768, -65535, -32767);
        for (i, a) in t.atan.iter_mut().enumerate() {
            // Not quite 180 / pi: only with this do all the entries come out the same.
            let degrees = ((i + 1) as f64 / 29.0).atan() * 57.297;
            *a = (degrees as i32 - 45).max(0);
        }
        // The original forgot the last one.
        t.atan[TBS as usize - 1] = 0;
        // "FUCK" is the original's seed, so that the table is always the same.
        let mut seed = u32::from_be_bytes(*b"FUCK");
        for r in &mut t.random {
            seed = seed.wrapping_mul(0x41c6_4e6d).wrapping_add(12345);
            *r = (seed >> 16) as u16;
        }
        t
    })
}

/// Entry `i` of the engine's table of random numbers.
#[inline]
pub fn random(i: u16) -> i32 {
    tables().random[(i & 1023) as usize] as i32
}

/// The sine of a whole angle in degrees, in 16.16 fixed point.
pub fn sin(degrees: i32) -> i32 {
    tables().sin[degrees.rem_euclid(360) as usize]
}

/// The cosine of a whole angle in degrees, in 16.16 fixed point.
pub fn cos(degrees: i32) -> i32 {
    sin(degrees.wrapping_add(90))
}

/// The angle of a direction in whole degrees, 0 to 359, with `dy` pointing up.
pub fn atan2(dy: i32, dx: i32) -> i32 {
    if dy == 0 {
        return if dx > 0 { 0 } else { 180 };
    }
    if dx == 0 {
        return if dy > 0 { 90 } else { 270 };
    }
    // Each quadrant counts away from its diagonal. Very flat or steep angles snap to the axis.
    let (ax, ay) = (dx.wrapping_abs(), dy.wrapping_abs());
    let flat = ax > ay;
    let a = if flat { ax.wrapping_mul(29) / ay } else { ay.wrapping_mul(29) / ax };
    let off = if (0..TBS).contains(&a) { tables().atan[a as usize] } else { 45 };
    match (dx > 0, dy > 0) {
        (true, true) if flat => 45 - off,
        (true, true) => 45 + off,
        (true, false) if flat && off == 45 => 0,
        (true, false) if flat => 315 + off,
        (true, false) if off == 45 => 260,
        (true, false) => 315 - off,
        (false, true) if flat => 135 + off,
        (false, true) => 135 - off,
        (false, false) if flat => 225 - off,
        (false, false) => 225 + off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles() {
        assert_eq!(sin(90), 65536);
        assert_eq!(sin(-90), -65535);
        assert_eq!(cos(0), 65536);
        assert_eq!(cos(-450), 0);
        assert_eq!(atan2(0, 5), 0);
        assert_eq!(atan2(10, 10), 45);
        assert_eq!(atan2(10, -10), 135);
        assert_eq!(atan2(-10, -10), 225);
        assert_eq!(atan2(-10, 10), 315);
        for degrees in (0..360).step_by(5) {
            let a = atan2(sin(degrees) >> 6, cos(degrees) >> 6);
            let off = (a - degrees).rem_euclid(360);
            // The table is a degree out in places, and the original snaps straight down to 260.
            assert!(off <= 1 || off >= 359 || degrees == 270, "{degrees}: {a}");
        }
    }

    /// Compares the calculated tables with sums over those in the ABUSE.EXE of 1996.
    #[test]
    fn same_as_the_original() {
        let t = tables();
        let sum = |values: &mut dyn Iterator<Item = i32>| -> i64 { values.zip(1i64..).map(|(v, n)| v as i64 * n).sum() };
        assert_eq!(sum(&mut t.sin.iter().copied()), -1351726109);
        assert_eq!(sum(&mut t.atan.iter().copied()), 58510570);
    }

    #[test]
    fn random_table() {
        assert_eq!(random(0), random(1024));
        assert!((0..1024).map(random).collect::<std::collections::HashSet<_>>().len() > 1000);
    }
}
