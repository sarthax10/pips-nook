//! `time.*` and `date.*`, from the local clock.

use windows::Win32::System::SystemInformation::GetLocalTime;

use super::Provider;
use crate::Values;

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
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

pub struct Time;

impl Provider for Time {
    fn update(&mut self, out: &mut Values) {
        fill(out);
    }
}

/// Also used directly by the dock clock, which doesn't go through a provider set.
pub fn fill(out: &mut Values) {
    // SAFETY: GetLocalTime only writes the returned struct.
    let t = unsafe { GetLocalTime() };
    let hour12 = if t.wHour % 12 == 0 { 12 } else { t.wHour % 12 };
    let day = DAYS[usize::from(t.wDayOfWeek) % 7];
    let month = MONTHS[usize::from(t.wMonth).saturating_sub(1) % 12];
    let mut put = |k: &str, v: String| {
        out.insert(k.to_string(), v);
    };
    put("time.hm", format!("{hour12}:{:02}", t.wMinute));
    put("time.hm24", format!("{:02}:{:02}", t.wHour, t.wMinute));
    put("time.ampm", if t.wHour < 12 { "AM" } else { "PM" }.into());
    put("time.seconds", format!("{:02}", t.wSecond));
    put("time.h", hour12.to_string());
    put("time.h24", format!("{:02}", t.wHour));
    put("time.mm", format!("{:02}", t.wMinute));
    put("date.weekday", day.into());
    put("date.weekday_caps", day.to_uppercase());
    put("date.month_caps", month.to_uppercase());
    put("date.day", t.wDay.to_string());
    put("date.month", month.into());
    put("date.year", t.wYear.to_string());
    put("date.short", format!("{} {}", day[..3].to_uppercase(), t.wDay));
    put("date.long", format!("{day} · {} {month}", t.wDay));
    put(
        "time.greeting",
        match t.wHour {
            5..=11 => "Good morning",
            12..=16 => "Good afternoon",
            17..=21 => "Good evening",
            _ => "Good night",
        }
        .into(),
    );
}
