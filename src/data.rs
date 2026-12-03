//! Live values widgets can show: {{time.hm}}, {{date.long}}, {{sys.cpu}}, {{weather.temp}} …

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

use crate::config::WeatherCfg;
use crate::http;
use crate::theme::Rgb;

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub fn time_vars(v: &mut HashMap<String, String>) {
    let t = unsafe { GetLocalTime() };
    let h12 = if t.wHour % 12 == 0 { 12 } else { t.wHour % 12 };
    let day = DAYS[t.wDayOfWeek as usize % 7];
    let month = MONTHS[(t.wMonth as usize).saturating_sub(1) % 12];
    v.insert("time.hm".into(), format!("{h12}:{:02}", t.wMinute));
    v.insert("time.hm24".into(), format!("{:02}:{:02}", t.wHour, t.wMinute));
    v.insert("time.ampm".into(), if t.wHour < 12 { "AM".into() } else { "PM".into() });
    v.insert("time.seconds".into(), format!("{:02}", t.wSecond));
    v.insert("date.weekday".into(), day.into());
    v.insert("date.day".into(), t.wDay.to_string());
    v.insert("date.month".into(), month.into());
    v.insert("date.year".into(), t.wYear.to_string());
    v.insert("date.short".into(), format!("{} {}", day[..3].to_uppercase(), t.wDay));
    v.insert("date.long".into(), format!("{day} · {} {month}", t.wDay));
}

/// CPU, memory and battery. CPU needs two readings, so this keeps the last one.
#[derive(Default)]
pub struct Sys { last: Option<(u64, u64)> }

fn ft(f: FILETIME) -> u64 { ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64 }

impl Sys {
    pub fn vars(&mut self, v: &mut HashMap<String, String>) {
        unsafe {
            let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let (busy_total, idle_t) = (ft(kernel) + ft(user), ft(idle));
                let cpu = match self.last {
                    Some((lt, li)) if busy_total > lt => {
                        let total = busy_total - lt;
                        100.0 * (1.0 - (idle_t - li) as f64 / total as f64)
                    }
                    _ => 0.0,
                };
                self.last = Some((busy_total, idle_t));
                put_pct(v, "sys.cpu", cpu);
            }
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() { put_pct(v, "sys.ram", m.dwMemoryLoad as f64); }
            let mut p = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut p).is_ok() && p.BatteryLifePercent <= 100 {
                let pct = p.BatteryLifePercent as f64;
                v.insert("sys.battery".into(), format!("{}%{}", pct as u32, if p.ACLineStatus == 1 { " ⚡" } else { "" }));
                v.insert("sys.battery_frac".into(), format!("{:.3}", pct / 100.0));
            } else {
                v.insert("sys.battery".into(), "plugged in".into());
                v.insert("sys.battery_frac".into(), "1".into());
            }
        }
    }
}

fn put_pct(v: &mut HashMap<String, String>, key: &str, pct: f64) {
    let pct = pct.clamp(0.0, 100.0);
    v.insert(key.into(), format!("{}", pct.round() as u32));
    v.insert(format!("{key}_frac"), format!("{:.3}", pct / 100.0));
}

// ---------------- weather (open-meteo.com, no account, only the city name is sent) ----------------

#[derive(Clone, Default)]
pub struct Weather { pub city: String, pub temp: f64, pub high: f64, pub low: f64, pub code: i64, pub day: bool, pub ok: bool }

pub type WeatherSlot = Arc<Mutex<Option<Weather>>>;

/// Fetch the weather in the background every 15 minutes. Does nothing if no city is set.
pub fn start_weather(cfg: &WeatherCfg) -> WeatherSlot {
    let slot: WeatherSlot = Arc::new(Mutex::new(None));
    if cfg.city.trim().is_empty() { return slot; }
    let (city, fahrenheit) = (cfg.city.trim().to_string(), cfg.units.eq_ignore_ascii_case("fahrenheit"));
    let out = slot.clone();
    std::thread::spawn(move || {
        let mut place: Option<(f64, f64, String)> = None;
        loop {
            if place.is_none() { place = geocode(&city); }
            let w = place.as_ref().and_then(|(lat, lon, name)| forecast(*lat, *lon, name, fahrenheit));
            let ok = w.is_some();
            if let Ok(mut s) = out.lock() { *s = Some(w.unwrap_or(Weather { city: city.clone(), ..Default::default() })); }
            // the only thing that ever wakes this thread; it ends with the process
            std::thread::sleep(Duration::from_secs(if ok { 15 * 60 } else { 2 * 60 }));
        }
    });
    slot
}

fn geocode(city: &str) -> Option<(f64, f64, String)> {
    let body = http::get("geocoding-api.open-meteo.com", &format!("/v1/search?count=1&language=en&format=json&name={}", http::encode(city)))?;
    let j: serde_json::Value = serde_json::from_str(&body).ok()?;
    let r = j.get("results")?.get(0)?;
    Some((r.get("latitude")?.as_f64()?, r.get("longitude")?.as_f64()?, r.get("name")?.as_str()?.to_string()))
}

fn forecast(lat: f64, lon: f64, name: &str, fahrenheit: bool) -> Option<Weather> {
    let unit = if fahrenheit { "&temperature_unit=fahrenheit" } else { "" };
    let path = format!("/v1/forecast?latitude={lat:.3}&longitude={lon:.3}&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min&forecast_days=1&timezone=auto{unit}");
    let j: serde_json::Value = serde_json::from_str(&http::get("api.open-meteo.com", &path)?).ok()?;
    let c = j.get("current")?;
    let d = j.get("daily")?;
    Some(Weather {
        city: name.to_string(),
        temp: c.get("temperature_2m")?.as_f64()?,
        code: c.get("weather_code")?.as_i64()?,
        day: c.get("is_day").and_then(|x| x.as_i64()).unwrap_or(1) == 1,
        high: d.get("temperature_2m_max")?.get(0)?.as_f64()?,
        low: d.get("temperature_2m_min")?.get(0)?.as_f64()?,
        ok: true,
    })
}

fn describe(code: i64) -> &'static str {
    match code {
        0 => "Clear", 1 => "Mostly clear", 2 => "Partly cloudy", 3 => "Cloudy", 45 | 48 => "Foggy",
        51..=57 => "Drizzle", 61..=67 => "Rain", 71..=77 => "Snow", 80..=82 => "Showers", 85 | 86 => "Snow showers",
        95..=99 => "Thunderstorm", _ => "—",
    }
}

pub fn weather_vars(slot: &WeatherSlot, cfg: &WeatherCfg, st: &crate::theme::Style, v: &mut HashMap<String, String>) {
    let w = slot.lock().ok().and_then(|s| s.clone());
    let deg = "°";
    match w {
        _ if cfg.city.trim().is_empty() => {
            v.insert("weather.city".into(), "Set your city in config.toml".into());
            v.insert("weather.temp".into(), "--".into());
            v.insert("weather.desc".into(), "Weather is off".into());
            v.insert("weather.hilo".into(), String::new());
            v.insert("weather.icon".into(), weather_icon(2, true, st));
        }
        Some(w) if w.ok => {
            v.insert("weather.city".into(), crate::draw::esc(&w.city));
            v.insert("weather.temp".into(), format!("{}{deg}", w.temp.round() as i64));
            v.insert("weather.desc".into(), describe(w.code).into());
            v.insert("weather.hilo".into(), format!("H {}{deg}  L {}{deg}", w.high.round() as i64, w.low.round() as i64));
            v.insert("weather.icon".into(), weather_icon(w.code, w.day, st));
        }
        other => {
            v.insert("weather.city".into(), crate::draw::esc(other.map(|w| w.city).as_deref().unwrap_or(cfg.city.trim())));
            v.insert("weather.temp".into(), "--".into());
            v.insert("weather.desc".into(), "Updating…".into());
            v.insert("weather.hilo".into(), String::new());
            v.insert("weather.icon".into(), weather_icon(2, true, st));
        }
    }
}

fn hex(c: Rgb) -> String { format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2) }

/// A hand-drawn weather picture in a 64×64 box, in the theme's colours.
pub fn weather_icon(code: i64, day: bool, st: &crate::theme::Style) -> String {
    let (ink, cream, accent) = (hex(st.ink), hex(st.cream), hex(st.accent));
    let o = format!(r#"stroke="{ink}" stroke-width="2.6" stroke-linejoin="round" stroke-linecap="round""#);
    let sun = |x: f32, y: f32, r: f32| format!(
        r#"<g>{rays}<circle cx="{x}" cy="{y}" r="{r}" fill="{accent}" {o}/></g>"#,
        rays = (0..8).map(|i| { let a = i as f32 * std::f32::consts::FRAC_PI_4; let (c, s) = (a.cos(), a.sin());
            format!(r#"<path d="M{} {} L{} {}" {o}/>"#, x + c * (r + 4.0), y + s * (r + 4.0), x + c * (r + 9.0), y + s * (r + 9.0)) }).collect::<String>());
    let moon = format!(r#"<path d="M40 10 A16 16 0 1 0 54 32 A12 12 0 1 1 40 10 Z" fill="{accent}" {o}/>"#);
    let cloud = |dy: f32| format!(r#"<path d="M16 {a} Q8 {a} 8 {b} Q8 {c} 16 {c} Q18 {d} 26 {e} Q34 {f} 40 {g} Q50 {h} 52 {i} Q58 {c} 56 {b} Q55 {a} 48 {a} Z" fill="{cream}" {o}/>"#,
        a = 50.0 + dy, b = 43.0 + dy, c = 36.0 + dy, d = 28.0 + dy, e = 27.0 + dy, f = 22.0 + dy, g = 26.0 + dy, h = 25.0 + dy, i = 33.0 + dy);
    let drops = |snow: bool| (0..3).map(|i| { let x = 20.0 + i as f32 * 12.0;
        if snow { format!(r#"<circle cx="{x}" cy="{}" r="2.6" fill="{cream}" {o}/>"#, 58.0 + (i % 2) as f32 * 3.0) }
        else { format!(r#"<path d="M{x} 55 L{} 62" {o}/>"#, x - 3.0) } }).collect::<String>();
    let celestial = if day { sun(24.0, 22.0, 9.0) } else { moon.clone() };
    match code {
        0 => if day { sun(32.0, 32.0, 13.0) } else { moon },
        1 | 2 => format!("{celestial}{}", cloud(4.0)),
        3 => cloud(0.0),
        45 | 48 => format!(r#"{}<path d="M10 56 L54 56 M16 62 L48 62" {o}/>"#, cloud(-4.0)),
        51..=67 | 80..=82 => format!("{}{}", cloud(-4.0), drops(false)),
        71..=77 | 85 | 86 => format!("{}{}", cloud(-4.0), drops(true)),
        95..=99 => format!(r#"{}<path d="M33 46 L27 56 L34 56 L29 64" fill="none" stroke="{accent}" stroke-width="3.4" stroke-linejoin="round" stroke-linecap="round"/>"#, cloud(-6.0)),
        _ => cloud(0.0),
    }
}
