//! Which sizes of a page picture are drawn and kept (pure).
//!
//! A page used to be stored once for every width asked: zooming step by step left up to 97
//! pictures of one page. Now a picture is drawn only at fixed steps (each about 1.41 times the
//! one before), a kept picture serves every request up to half its width, and drawing a larger
//! picture drops the kept ones it makes needless. A page then keeps a few sizes, at most about
//! one per doubling of the width.

/// Narrowest picture.
pub const MIN_WIDTH: u32 = 16;
/// Widest picture.
pub const MAX_WIDTH: u32 = 8192;
/// Pixels a picture has at most, unless the request itself asks for more (as the viewer).
pub const MAX_PIXELS: f64 = 16_000_000.0;

/// The widths pictures are drawn at: 16 × √2ⁿ, from 16 to 8192 px.
fn steps() -> impl Iterator<Item = u32> {
    (0..=18).map(|n| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 16..=8192
        let w = (f64::from(MIN_WIDTH) * std::f64::consts::SQRT_2.powi(n)).round() as u32;
        w.min(MAX_WIDTH)
    })
}

/// The width to draw for a request of `want` pixels on a page of this shape (height / width):
/// the next step, never narrower than asked, and not above [`MAX_PIXELS`] unless asked.
#[must_use]
pub fn draw_width(want: u32, aspect: f32) -> u32 {
    let want = want.clamp(MIN_WIDTH, MAX_WIDTH);
    let step = steps().find(|&s| s >= want).unwrap_or(MAX_WIDTH);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // positive, bounded below
    let cap = (MAX_PIXELS / f64::from(aspect.max(0.01))).sqrt().floor() as u32;
    step.min(cap.max(want))
}

/// Which kept width serves a request of `want` pixels: the narrowest at least as wide and at
/// most twice as wide (a picture shown at up to half its width stays sharp).
#[must_use]
pub fn pick(kept: &[u32], want: u32) -> Option<usize> {
    let want = want.clamp(MIN_WIDTH, MAX_WIDTH);
    kept.iter()
        .enumerate()
        .filter(|&(_, &w)| w >= want && u64::from(w) <= 2 * u64::from(want))
        .min_by_key(|&(_, &w)| w)
        .map(|(i, _)| i)
}

/// Whether a kept width stays after a picture `drawn` pixels wide was added: one wider than
/// half of it and narrower than it is needless (the new picture serves its requests or more).
#[must_use]
pub fn stays(kept: u32, drawn: u32) -> bool {
    !(2 * u64::from(kept) > u64::from(drawn) && kept < drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keep what the engine keeps after one request (the same rules, without drawing).
    fn ask(kept: &mut Vec<u32>, want: u32) -> u32 {
        if let Some(i) = pick(kept, want) {
            return kept[i];
        }
        let w = draw_width(want, 1.4);
        kept.retain(|&k| stays(k, w));
        kept.push(w);
        w
    }

    #[test]
    fn a_picture_is_never_narrower_than_asked_and_at_most_twice_as_wide() {
        let mut kept = vec![];
        for want in (16..=8192).step_by(7).chain((16..=8192).rev().step_by(13)) {
            let got = ask(&mut kept, want);
            assert!(got >= want, "{got} for {want}");
            assert!(u64::from(got) <= 2 * u64::from(want), "{got} for {want}");
        }
    }

    #[test]
    fn zooming_step_by_step_keeps_a_few_sizes_of_a_page() {
        let mut kept = vec![];
        let mut drawn = 0;
        for want in (600..=3000)
            .step_by(10)
            .chain((600..=3000).rev().step_by(10))
        {
            let before = kept.clone();
            ask(&mut kept, want);
            drawn += usize::from(kept != before);
        }
        // Before, every one of these 482 widths was a new picture.
        assert!(kept.len() <= 3, "{kept:?}");
        assert!(drawn <= 8, "{drawn} pictures drawn");
    }

    #[test]
    fn going_back_and_forth_between_two_zooms_draws_nothing_new() {
        let mut kept = vec![];
        ask(&mut kept, 1100);
        ask(&mut kept, 1500);
        let settled = kept.clone();
        for _ in 0..20 {
            ask(&mut kept, 1100);
            ask(&mut kept, 1500);
        }
        assert_eq!(kept, settled);
    }

    #[test]
    fn small_pictures_stay_small() {
        // A thumbnail is not served by a page drawn for reading.
        let mut kept = vec![2896];
        assert_eq!(ask(&mut kept, 280), 362);
        assert!(kept.contains(&2896));
    }

    #[test]
    fn very_long_pages_stay_under_the_pixel_limit_unless_asked() {
        // A page 20 times as tall as it is wide.
        let w = draw_width(800, 20.0);
        assert!(f64::from(w) * f64::from(w) * 20.0 <= MAX_PIXELS);
        assert!(w >= 800);
        assert_eq!(draw_width(1000, 20.0), 1000);
    }

    #[test]
    fn widths_outside_the_range_are_brought_into_it() {
        assert_eq!(draw_width(1, 1.0), MIN_WIDTH);
        assert_eq!(draw_width(99_999, 0.5), MAX_WIDTH);
        assert_eq!(pick(&[MAX_WIDTH], 99_999), Some(0));
    }
}
