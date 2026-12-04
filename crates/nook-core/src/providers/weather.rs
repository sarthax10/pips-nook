//! `weather.*` from Open-Meteo (free, no account). Only the city name leaves the computer,
//! and only when the user has typed one in. A background thread refreshes every 15 minutes and
//! stops as soon as the provider is dropped (on reload or quit).

use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::Provider;
use crate::config::Location;
use crate::template::escape;
use crate::theme::{Style, hex};
use crate::{Values, net};

const REFRESH: Duration = Duration::from_secs(15 * 60);
const RETRY: Duration = Duration::from_secs(2 * 60);

#[derive(Clone, Default)]
struct Reading {
    city: String,
    temp: f64,
    high: f64,
    low: f64,
    code: i64,
    day: bool,
    feels: f64,
    humidity: f64,
    wind: f64,
    /// The next days: (weekday, weather code, high, low).
    days: Vec<(&'static str, i64, f64, f64)>,
}

/// Days ahead in `weather.d1.*` … `weather.d3.*`.
const DAYS_AHEAD: usize = 3;

#[derive(Default)]
struct Shared {
    reading: Option<Reading>,
    failed: bool,
    stop: bool,
}

pub struct Weather {
    city: String,
    wind_unit: &'static str,
    style: Style,
    shared: Arc<(Mutex<Shared>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl Weather {
    pub fn start(location: &Location, style: &Style) -> Self {
        let city = location.city.trim().to_string();
        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        let worker = (!city.is_empty()).then(|| {
            let (city, fahrenheit, shared) = (city.clone(), location.fahrenheit, shared.clone());
            std::thread::Builder::new().name("weather".into()).spawn(move || run(&city, fahrenheit, &shared)).ok()
        });
        let wind_unit = if location.fahrenheit { "mph" } else { "km/h" };
        Self { city, wind_unit, style: style.clone(), shared, worker: worker.flatten() }
    }
}

impl Drop for Weather {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        if let Ok(mut s) = lock.lock() {
            s.stop = true;
        }
        wake.notify_all();
        // the worker may be mid-request (15 s timeout); don't hold up the caller for it
        drop(self.worker.take());
    }
}

fn run(city: &str, fahrenheit: bool, shared: &(Mutex<Shared>, Condvar)) {
    let (lock, wake) = shared;
    let mut place = None;
    loop {
        if place.is_none() {
            place = geocode(city);
        }
        let reading = place.as_ref().and_then(|(lat, lon, name)| forecast(*lat, *lon, name, fahrenheit));
        let Ok(mut s) = lock.lock() else { return };
        s.failed = reading.is_none();
        let wait = if reading.is_some() { REFRESH } else { RETRY };
        if reading.is_some() {
            s.reading = reading;
        }
        // sleep until the next refresh, or until told to stop
        let Ok((s, _)) = wake.wait_timeout_while(s, wait, |s| !s.stop) else { return };
        if s.stop {
            return;
        }
    }
}

fn geocode(city: &str) -> Option<(f64, f64, String)> {
    let path = format!("/v1/search?count=1&language=en&format=json&name={}", net::encode(city));
    let json: serde_json::Value = serde_json::from_str(&net::get("geocoding-api.open-meteo.com", &path)?).ok()?;
    let r = json.get("results")?.get(0)?;
    Some((r.get("latitude")?.as_f64()?, r.get("longitude")?.as_f64()?, r.get("name")?.as_str()?.to_string()))
}

fn forecast(lat: f64, lon: f64, name: &str, fahrenheit: bool) -> Option<Reading> {
    let unit = if fahrenheit { "&temperature_unit=fahrenheit&wind_speed_unit=mph" } else { "" };
    let path = format!(
        "/v1/forecast?latitude={lat:.3}&longitude={lon:.3}\
         &current=temperature_2m,weather_code,is_day,apparent_temperature,relative_humidity_2m,wind_speed_10m\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days={}&timezone=auto{unit}",
        DAYS_AHEAD + 1
    );
    let json: serde_json::Value = serde_json::from_str(&net::get("api.open-meteo.com", &path)?).ok()?;
    let (current, daily) = (json.get("current")?, json.get("daily")?);
    let column = |k: &str, i: usize| daily.get(k).and_then(|c| c.get(i));
    let days = (1..=DAYS_AHEAD)
        .filter_map(|i| {
            let date = column("time", i)?.as_str()?;
            let code = column("weather_code", i)?.as_i64()?;
            let (high, low) = (column("temperature_2m_max", i)?.as_f64()?, column("temperature_2m_min", i)?.as_f64()?);
            Some((weekday_short(date)?, code, high, low))
        })
        .collect();
    let number = |k: &str| current.get(k).and_then(serde_json::Value::as_f64).unwrap_or(f64::NAN);
    Some(Reading {
        feels: number("apparent_temperature"),
        humidity: number("relative_humidity_2m"),
        wind: number("wind_speed_10m"),
        days,
        city: name.to_string(),
        temp: current.get("temperature_2m")?.as_f64()?,
        code: current.get("weather_code")?.as_i64()?,
        day: current.get("is_day").and_then(serde_json::Value::as_i64).unwrap_or(1) == 1,
        high: daily.get("temperature_2m_max")?.get(0)?.as_f64()?,
        low: daily.get("temperature_2m_min")?.get(0)?.as_f64()?,
    })
}

/// `"2026-12-04"` → `"Fri"`.
fn weekday_short(date: &str) -> Option<&'static str> {
    let mut parts = date.splitn(3, '-').map(|p| p.parse::<i32>().ok());
    let (mut y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    // Sakamoto's method; 0 = Sunday
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    if !(1..=12).contains(&m) {
        return None;
    }
    if m < 3 {
        y -= 1;
    }
    let w = (y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d).rem_euclid(7);
    Some(["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][w as usize])
}

fn describe(code: i64) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mostly clear",
        2 => "Partly cloudy",
        3 => "Cloudy",
        45 | 48 => "Foggy",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        85 | 86 => "Snow showers",
        95..=99 => "Thunderstorm",
        _ => "",
    }
}

impl Provider for Weather {
    fn update(&mut self, out: &mut Values) {
        let (reading, failed) = self.shared.0.lock().map(|s| (s.reading.clone(), s.failed)).unwrap_or_default();
        let mut put = |k: &str, v: String| {
            out.insert(format!("weather.{k}"), v);
        };
        match reading {
            Some(r) => {
                put("ok", "true".into());
                put("city", escape(&r.city));
                put("temp", format!("{}°", r.temp.round() as i64));
                put("desc", describe(r.code).into());
                put("hilo", format!("H {}°  L {}°", r.high.round() as i64, r.low.round() as i64));
                put("icon", weather_icon(r.code, r.day, &self.style));
                let degrees = |v: f64| if v.is_nan() { "--".to_string() } else { format!("{}°", v.round() as i64) };
                put("feels", format!("Feels like {}", degrees(r.feels)));
                put(
                    "humidity",
                    if r.humidity.is_nan() { "--".into() } else { format!("{}%", r.humidity.round() as i64) },
                );
                put(
                    "wind",
                    if r.wind.is_nan() { "--".into() } else { format!("{} {}", r.wind.round() as i64, self.wind_unit) },
                );
                for (i, (name, code, high, low)) in r.days.iter().enumerate() {
                    let n = i + 1;
                    put(&format!("d{n}.name"), (*name).into());
                    put(&format!("d{n}.icon"), weather_icon(*code, true, &self.style));
                    put(&format!("d{n}.hi"), degrees(*high));
                    put(&format!("d{n}.lo"), degrees(*low));
                }
            }
            None => {
                let (city, desc) = if self.city.is_empty() {
                    ("Add your city in Settings".to_string(), "Weather is off")
                } else {
                    (escape(&self.city), if failed { "Can't reach the weather" } else { "Updating…" })
                };
                put("ok", String::new());
                put("city", city);
                put("temp", "--".into());
                put("desc", desc.into());
                put("hilo", String::new());
                put("icon", weather_icon(2, true, &self.style));
                for k in ["feels", "humidity", "wind"] {
                    put(k, String::new());
                }
                for n in 1..=DAYS_AHEAD {
                    put(&format!("d{n}.name"), String::new());
                    put(&format!("d{n}.icon"), String::new());
                    put(&format!("d{n}.hi"), String::new());
                    put(&format!("d{n}.lo"), String::new());
                }
            }
        }
    }
}

/// A hand-drawn weather picture in a 64×64 box, in the theme's colours.
pub fn weather_icon(code: i64, day: bool, st: &Style) -> String {
    let (ink, cream, accent) = (hex(st.ink), hex(st.cream), hex(st.accent));
    let line = format!(r#"stroke="{ink}" stroke-width="2.6" stroke-linejoin="round" stroke-linecap="round""#);
    let sun = |x: f32, y: f32, r: f32| {
        let rays: String = (0..8)
            .map(|i| {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                format!(
                    r#"<path d="M{} {} L{} {}" {line}/>"#,
                    x + c * (r + 4.0),
                    y + s * (r + 4.0),
                    x + c * (r + 9.0),
                    y + s * (r + 9.0)
                )
            })
            .collect();
        format!(r#"<g>{rays}<circle cx="{x}" cy="{y}" r="{r}" fill="{accent}" {line}/></g>"#)
    };
    let moon = format!(r#"<path d="M40 10 A16 16 0 1 0 54 32 A12 12 0 1 1 40 10 Z" fill="{accent}" {line}/>"#);
    let cloud = |dy: f32| {
        format!(
            r#"<path d="M16 {a} Q8 {a} 8 {b} Q8 {c} 16 {c} Q18 {d} 26 {e} Q34 {f} 40 {g} Q50 {h} 52 {i} Q58 {c} 56 {b} Q55 {a} 48 {a} Z" fill="{cream}" {line}/>"#,
            a = 50.0 + dy,
            b = 43.0 + dy,
            c = 36.0 + dy,
            d = 28.0 + dy,
            e = 27.0 + dy,
            f = 22.0 + dy,
            g = 26.0 + dy,
            h = 25.0 + dy,
            i = 33.0 + dy
        )
    };
    let drops = |snow: bool| -> String {
        (0..3)
            .map(|i| {
                let x = 20.0 + i as f32 * 12.0;
                if snow {
                    format!(r#"<circle cx="{x}" cy="{}" r="2.6" fill="{cream}" {line}/>"#, 58.0 + (i % 2) as f32 * 3.0)
                } else {
                    format!(r#"<path d="M{x} 55 L{} 62" {line}/>"#, x - 3.0)
                }
            })
            .collect()
    };
    let sky = if day { sun(24.0, 22.0, 9.0) } else { moon.clone() };
    match code {
        0 if day => sun(32.0, 32.0, 13.0),
        0 => moon,
        1 | 2 => format!("{sky}{}", cloud(4.0)),
        45 | 48 => format!(r#"{}<path d="M10 56 L54 56 M16 62 L48 62" {line}/>"#, cloud(-4.0)),
        51..=67 | 80..=82 => format!("{}{}", cloud(-4.0), drops(false)),
        71..=77 | 85 | 86 => format!("{}{}", cloud(-4.0), drops(true)),
        95..=99 => format!(
            r#"{}<path d="M33 46 L27 56 L34 56 L29 64" fill="none" stroke="{accent}" stroke-width="3.4" stroke-linejoin="round" stroke-linecap="round"/>"#,
            cloud(-6.0)
        ),
        _ => cloud(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::weekday_short;

    #[test]
    fn weekdays() {
        assert_eq!(weekday_short("2026-12-04"), Some("Fri"));
        assert_eq!(weekday_short("2024-02-29"), Some("Thu"));
        assert_eq!(weekday_short("2000-01-01"), Some("Sat"));
        assert_eq!(weekday_short("nonsense"), None);
    }
}
