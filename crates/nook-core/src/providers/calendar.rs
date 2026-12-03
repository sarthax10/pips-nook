//! `calendar.*`: this month as a ready-drawn grid, in the theme's colours.

use windows::Win32::System::SystemInformation::GetLocalTime;

use super::Provider;
use crate::Values;
use crate::template::escape;
use crate::theme::{Style, hex};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// Cell size of the grid; the whole grid is 7 × CELL wide and 7 × CELL tall (header row + 6 weeks).
const CELL: u32 = 28;

pub struct Calendar {
    style: Style,
    font: String,
    /// (year, month, day) the cached grid was drawn for.
    drawn_for: (u16, u16, u16),
    grid: String,
}

impl Calendar {
    pub fn new(style: &Style, font: &str) -> Self {
        Self { style: style.clone(), font: escape(font), drawn_for: (0, 0, 0), grid: String::new() }
    }

    fn draw(&self, year: u16, month: u16, day: u16, weekday: u16) -> String {
        let (ink, accent) = (hex(self.style.ink), hex(self.style.accent));
        let font = &self.font;
        // weekday of the 1st, with Monday as the first column
        let first = (i32::from(weekday) - (i32::from(day) - 1)).rem_euclid(7);
        let first_col = (first + 6) % 7;
        let days = days_in_month(year, month);
        let half = CELL / 2;
        let mut svg = String::new();
        for (i, letter) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
            let x = i as u32 * CELL + half;
            svg.push_str(&format!(
                r#"<text x="{x}" y="{}" text-anchor="middle" font-family="{font}" font-weight="800" font-size="11" fill="{ink}" opacity=".55">{letter}</text>"#,
                half + 4
            ));
        }
        for d in 1..=u32::from(days) {
            let index = first_col as u32 + d - 1;
            let (col, row) = (index % 7, index / 7 + 1);
            let (cx, cy) = (col * CELL + half, row * CELL + half);
            let today = d == u32::from(day);
            if today {
                svg.push_str(&format!(
                    r#"<circle cx="{cx}" cy="{}" r="12" fill="{accent}" stroke="{ink}" stroke-width="2"/>"#,
                    cy - 1
                ));
            }
            let weight = if today { "800" } else { "700" };
            let faded = if col >= 5 && !today { r#" opacity=".6""# } else { "" };
            svg.push_str(&format!(
                r#"<text x="{cx}" y="{}" text-anchor="middle" font-family="{font}" font-weight="{weight}" font-size="12.5" fill="{ink}"{faded}>{d}</text>"#,
                cy + 4
            ));
        }
        svg
    }
}

fn days_in_month(year: u16, month: u16) -> u16 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Provider for Calendar {
    fn update(&mut self, out: &mut Values) {
        // SAFETY: GetLocalTime only writes the returned struct.
        let t = unsafe { GetLocalTime() };
        let key = (t.wYear, t.wMonth, t.wDay);
        if key != self.drawn_for {
            self.grid = self.draw(t.wYear, t.wMonth, t.wDay, t.wDayOfWeek);
            self.drawn_for = key;
        }
        let month = MONTHS[usize::from(t.wMonth).saturating_sub(1) % 12];
        out.insert("calendar.month".into(), month.into());
        out.insert("calendar.title".into(), format!("{month} {}", t.wYear));
        out.insert("calendar.grid".into(), self.grid.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::days_in_month;

    #[test]
    fn month_lengths() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2026, 4), 30);
        assert_eq!(days_in_month(2026, 12), 31);
    }
}
