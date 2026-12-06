#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    LeftHalf,
    RightHalf,
    LeftThird,
    CenterThird,
    RightThird,
    LeftTwoThirds,
    RightTwoThirds,
    LeftNineTenths,
    RightNineTenths,
    LeftTenth,
    RightTenth,
    Center,
    Maximize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GapConfig {
    pub outer: i32,
    pub inner: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn from_ltrb(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }
}

/// Calculates the target visual rectangle for `action` within `work_area`.
///
/// Returns `None` for `Action::Maximize`, which is handled via `ShowWindow(..., SW_MAXIMIZE)`.
pub fn calculate_target_rect(
    work_area: Rect,
    gap: GapConfig,
    action: Action,
    current_window_size: (i32, i32),
) -> Option<Rect> {
    if action == Action::Maximize {
        return None;
    }

    if action == Action::Center {
        let (win_w, win_h) = current_window_size;
        let x = work_area.x + (work_area.width - win_w) / 2;
        let y = work_area.y + (work_area.height - win_h) / 2;
        return Some(Rect::new(x, y, win_w, win_h));
    }

    let outer = gap.outer.max(0);
    let inner = gap.inner.max(0);

    let avail_x = work_area.x + outer;
    let avail_y = work_area.y + outer;
    let avail_w = (work_area.width - 2 * outer).max(1);
    let avail_h = (work_area.height - 2 * outer).max(1);

    let rect = match action {
        Action::LeftHalf => {
            let half_w = ((avail_w - inner) / 2).max(1);
            Rect::new(avail_x, avail_y, half_w, avail_h)
        }
        Action::RightHalf => {
            let half_w = ((avail_w - inner) / 2).max(1);
            let x = avail_x + half_w + inner;
            let w = (avail_w - half_w - inner).max(1);
            Rect::new(x, avail_y, w, avail_h)
        }
        Action::LeftThird => {
            let col_w = ((avail_w - 2 * inner) / 3).max(1);
            Rect::new(avail_x, avail_y, col_w, avail_h)
        }
        Action::CenterThird => {
            let col_w = ((avail_w - 2 * inner) / 3).max(1);
            let x = avail_x + col_w + inner;
            Rect::new(x, avail_y, col_w, avail_h)
        }
        Action::RightThird => {
            let col_w = ((avail_w - 2 * inner) / 3).max(1);
            let x = avail_x + 2 * (col_w + inner);
            let w = (avail_w - 2 * (col_w + inner)).max(1);
            Rect::new(x, avail_y, w, avail_h)
        }
        Action::LeftTwoThirds => {
            let col_w = ((avail_w - 2 * inner) / 3).max(1);
            let w = (2 * col_w + inner).max(1);
            Rect::new(avail_x, avail_y, w, avail_h)
        }
        Action::RightTwoThirds => {
            let col_w = ((avail_w - 2 * inner) / 3).max(1);
            let x = avail_x + col_w + inner;
            let w = (avail_w - col_w - inner).max(1);
            Rect::new(x, avail_y, w, avail_h)
        }
        Action::LeftNineTenths => {
            let usable_w = (avail_w - inner).max(0) as i64;
            let nine_w = ((usable_w * 9 / 10) as i32).max(1);
            Rect::new(avail_x, avail_y, nine_w, avail_h)
        }
        Action::RightTenth => {
            let usable_w = (avail_w - inner).max(0) as i64;
            let nine_w = ((usable_w * 9 / 10) as i32).max(1);
            let x = avail_x + nine_w + inner;
            let w = (avail_w - nine_w - inner).max(1);
            Rect::new(x, avail_y, w, avail_h)
        }
        Action::LeftTenth => {
            let tenth_w = ((avail_w - inner) / 10).max(1);
            Rect::new(avail_x, avail_y, tenth_w, avail_h)
        }
        Action::RightNineTenths => {
            let tenth_w = ((avail_w - inner) / 10).max(1);
            let x = avail_x + tenth_w + inner;
            let w = (avail_w - tenth_w - inner).max(1);
            Rect::new(x, avail_y, w, avail_h)
        }
        Action::Center | Action::Maximize => unreachable!(),
    };

    Some(rect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_without_gap() {
        let work = Rect::new(0, 0, 1920, 1040);
        let gap = GapConfig { outer: 0, inner: 0 };

        assert_eq!(
            calculate_target_rect(work, gap, Action::LeftHalf, (800, 600)),
            Some(Rect::new(0, 0, 960, 1040))
        );
        assert_eq!(
            calculate_target_rect(work, gap, Action::RightHalf, (800, 600)),
            Some(Rect::new(960, 0, 960, 1040))
        );
    }

    #[test]
    fn halves_with_gap() {
        let work = Rect::new(0, 0, 1920, 1040);
        let gap = GapConfig {
            outer: 10,
            inner: 8,
        };
        // avail_w = 1900, half_w = (1900 - 8) / 2 = 946
        assert_eq!(
            calculate_target_rect(work, gap, Action::LeftHalf, (800, 600)),
            Some(Rect::new(10, 10, 946, 1020))
        );
        assert_eq!(
            calculate_target_rect(work, gap, Action::RightHalf, (800, 600)),
            Some(Rect::new(964, 10, 946, 1020))
        );
    }

    #[test]
    fn thirds_and_two_thirds_align_flush() {
        let work = Rect::new(100, 40, 2560, 1400);
        let gap = GapConfig {
            outer: 12,
            inner: 10,
        };

        let left_third = calculate_target_rect(work, gap, Action::LeftThird, (800, 600)).unwrap();
        let center_third =
            calculate_target_rect(work, gap, Action::CenterThird, (800, 600)).unwrap();
        let right_third =
            calculate_target_rect(work, gap, Action::RightThird, (800, 600)).unwrap();
        let left_two =
            calculate_target_rect(work, gap, Action::LeftTwoThirds, (800, 600)).unwrap();
        let right_two =
            calculate_target_rect(work, gap, Action::RightTwoThirds, (800, 600)).unwrap();

        assert_eq!(left_third.x + left_third.width + gap.inner, center_third.x);
        assert_eq!(center_third.x + center_third.width + gap.inner, right_third.x);
        assert_eq!(right_third.x + right_third.width, work.x + work.width - gap.outer);

        assert_eq!(left_two.x + left_two.width + gap.inner, right_third.x);
        assert_eq!(left_third.x + left_third.width + gap.inner, right_two.x);
        assert_eq!(right_two.x + right_two.width, work.x + work.width - gap.outer);
    }

    #[test]
    fn nine_one_without_gap() {
        let work = Rect::new(0, 0, 1920, 1040);
        let gap = GapConfig { outer: 0, inner: 0 };

        assert_eq!(
            calculate_target_rect(work, gap, Action::LeftNineTenths, (800, 600)),
            Some(Rect::new(0, 0, 1728, 1040))
        );
        assert_eq!(
            calculate_target_rect(work, gap, Action::RightTenth, (800, 600)),
            Some(Rect::new(1728, 0, 192, 1040))
        );
        assert_eq!(
            calculate_target_rect(work, gap, Action::LeftTenth, (800, 600)),
            Some(Rect::new(0, 0, 192, 1040))
        );
        assert_eq!(
            calculate_target_rect(work, gap, Action::RightNineTenths, (800, 600)),
            Some(Rect::new(192, 0, 1728, 1040))
        );
    }

    #[test]
    fn nine_one_with_gap_aligns_flush() {
        let work = Rect::new(100, 40, 2560, 1400);
        let gap = GapConfig {
            outer: 12,
            inner: 10,
        };

        let left_nine =
            calculate_target_rect(work, gap, Action::LeftNineTenths, (800, 600)).unwrap();
        let right_tenth =
            calculate_target_rect(work, gap, Action::RightTenth, (800, 600)).unwrap();
        let left_tenth =
            calculate_target_rect(work, gap, Action::LeftTenth, (800, 600)).unwrap();
        let right_nine =
            calculate_target_rect(work, gap, Action::RightNineTenths, (800, 600)).unwrap();

        let right_edge = work.x + work.width - gap.outer;

        // 9:1 pair (left 9/10 + right 1/10)
        assert_eq!(left_nine.x, work.x + gap.outer);
        assert_eq!(left_nine.x + left_nine.width + gap.inner, right_tenth.x);
        assert_eq!(right_tenth.x + right_tenth.width, right_edge);

        // 1:9 pair (left 1/10 + right 9/10)
        assert_eq!(left_tenth.x, work.x + gap.outer);
        assert_eq!(left_tenth.x + left_tenth.width + gap.inner, right_nine.x);
        assert_eq!(right_nine.x + right_nine.width, right_edge);
    }

    #[test]
    fn center_preserves_window_size() {
        let work = Rect::new(0, 0, 1920, 1040);
        let gap = GapConfig {
            outer: 16,
            inner: 16,
        };
        assert_eq!(
            calculate_target_rect(work, gap, Action::Center, (800, 600)),
            Some(Rect::new(560, 220, 800, 600))
        );
    }

    #[test]
    fn maximize_returns_none() {
        let work = Rect::new(0, 0, 1920, 1040);
        assert_eq!(
            calculate_target_rect(work, GapConfig::default(), Action::Maximize, (800, 600)),
            None
        );
    }
}
