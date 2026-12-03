//! `system.*`: CPU, memory and battery.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

use super::Provider;
use crate::Values;

/// CPU use needs two readings, so the previous one is kept.
#[derive(Default)]
pub struct System {
    last: Option<(u64, u64)>,
}

fn ticks(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

/// Circumference of a ring with radius 30, the size `*_ring` values are made for.
const RING: f64 = 2.0 * std::f64::consts::PI * 30.0;

/// `key` (0–100), `key_frac` (0–1) and `key_ring`: a `stroke-dasharray` that fills a radius-30 ring.
fn put_percent(out: &mut Values, key: &str, percent: f64) {
    let p = percent.clamp(0.0, 100.0);
    out.insert(key.to_string(), format!("{}", p.round() as u32));
    out.insert(format!("{key}_frac"), format!("{:.3}", p / 100.0));
    out.insert(format!("{key}_ring"), format!("{:.1} {:.1}", RING * p / 100.0, RING));
}

impl Provider for System {
    fn update(&mut self, out: &mut Values) {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: the out-pointers are valid for the duration of the call.
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_ok() {
            // kernel time includes idle time
            let (total, idle) = (ticks(kernel) + ticks(user), ticks(idle));
            let cpu = match self.last {
                Some((t0, i0)) if total > t0 => 100.0 * (1.0 - (idle - i0) as f64 / (total - t0) as f64),
                _ => 0.0,
            };
            self.last = Some((total, idle));
            put_percent(out, "system.cpu", cpu);
        }

        let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: dwLength is set as the API requires.
        if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
            put_percent(out, "system.memory", f64::from(mem.dwMemoryLoad));
        }

        let mut power = SYSTEM_POWER_STATUS::default();
        // SAFETY: writes only the struct passed in.
        let has_battery = unsafe { GetSystemPowerStatus(&mut power) }.is_ok() && power.BatteryLifePercent <= 100;
        if has_battery {
            let charging = if power.ACLineStatus == 1 { " ⚡" } else { "" };
            out.insert("system.battery".into(), format!("{}%{charging}", power.BatteryLifePercent));
            put_percent(out, "system.battery_level", f64::from(power.BatteryLifePercent));
            out.insert("system.battery_frac".into(), format!("{:.3}", f64::from(power.BatteryLifePercent) / 100.0));
        } else {
            out.insert("system.battery".into(), "plugged in".into());
            put_percent(out, "system.battery_level", 100.0);
            out.insert("system.battery_frac".into(), "1".into());
        }
    }
}
