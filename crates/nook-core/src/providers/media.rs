//! `media.*`: what's playing, from Windows' media controls (the same source as the media panel in
//! quick settings), so it works with Spotify, browsers, the Media Player and anything else that
//! shows up there. Nothing goes online.
//!
//! Windows' media API is asynchronous and can be slow, so a background thread polls it once a
//! second and runs the play/pause/skip actions widgets ask for.

use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;

use super::Provider;
use crate::Values;
use crate::template::escape;

const POLL: Duration = Duration::from_secs(1);
/// Cover art bigger than this isn't shown (it would make every redraw slow).
const MAX_ART_BYTES: u64 = 600 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Toggle,
    Next,
    Previous,
}

#[derive(Clone, Default, PartialEq)]
struct NowPlaying {
    title: String,
    artist: String,
    app: String,
    playing: bool,
    /// Seconds.
    position: f64,
    duration: f64,
    /// A `data:` URI of the cover art, if the app provides one.
    art: String,
}

#[derive(Default)]
struct Shared {
    now: Option<NowPlaying>,
    command: Option<Command>,
    stop: bool,
}

pub struct Media {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl Media {
    pub fn start() -> Self {
        let shared = Arc::new((Mutex::new(Shared::default()), Condvar::new()));
        let for_worker = shared.clone();
        let worker = std::thread::Builder::new().name("media".into()).spawn(move || run(&for_worker)).ok();
        Self { shared, worker }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        if let Ok(mut s) = lock.lock() {
            s.stop = true;
        }
        wake.notify_all();
        drop(self.worker.take());
    }
}

fn run(shared: &(Mutex<Shared>, Condvar)) {
    // SAFETY: initialising COM for this thread, which we own; balanced below.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let manager = Manager::RequestAsync().and_then(|op| op.get()).ok();
    let mut last_art_for = String::new();
    let mut art = String::new();
    let (lock, wake) = shared;
    loop {
        let command = lock.lock().ok().and_then(|mut s| s.command.take());
        let session = manager.as_ref().and_then(|m| m.GetCurrentSession().ok());
        if let (Some(session), Some(command)) = (&session, command) {
            let _ = match command {
                Command::Toggle => session.TryTogglePlayPauseAsync().and_then(|op| op.get()),
                Command::Next => session.TrySkipNextAsync().and_then(|op| op.get()),
                Command::Previous => session.TrySkipPreviousAsync().and_then(|op| op.get()),
            };
        }
        let now = session.as_ref().and_then(|s| read(s, &mut last_art_for, &mut art));

        let Ok(mut s) = lock.lock() else { break };
        s.now = now;
        let Ok((s, _)) = wake.wait_timeout_while(s, POLL, |s| !s.stop && s.command.is_none()) else { break };
        if s.stop {
            break;
        }
    }
    if com {
        // SAFETY: balances the successful CoInitializeEx above, on the same thread.
        unsafe { CoUninitialize() };
    }
}

fn read(session: &Session, art_for: &mut String, art: &mut String) -> Option<NowPlaying> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string();
    if title.is_empty() {
        return None;
    }
    let artist = props.Artist().map(|a| a.to_string()).unwrap_or_default();
    let key = format!("{title}\u{1}{artist}");
    if *art_for != key {
        // only fetch the cover when the track changes
        *art = props.Thumbnail().ok().and_then(|t| cover_art(&t)).unwrap_or_default();
        *art_for = key;
    }
    let playing =
        session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|status| status == Status::Playing);
    let (mut position, mut duration) = (0.0, 0.0);
    if let Ok(timeline) = session.GetTimelineProperties() {
        let secs = |ticks: i64| ticks as f64 / 10_000_000.0;
        let start = timeline.StartTime().map(|t| t.Duration).unwrap_or(0);
        duration = secs(timeline.EndTime().map(|t| t.Duration).unwrap_or(0) - start);
        position = secs(timeline.Position().map(|t| t.Duration).unwrap_or(0) - start);
        // apps only report the position now and then; carry it forward while playing
        if playing {
            if let Ok(updated) = timeline.LastUpdatedTime() {
                // SAFETY: no preconditions.
                let now = unsafe { GetSystemTimePreciseAsFileTime() };
                let now = (i64::from(now.dwHighDateTime) << 32) | i64::from(now.dwLowDateTime);
                position += secs((now - updated.UniversalTime).max(0));
            }
        }
        if duration > 0.0 {
            position = position.clamp(0.0, duration);
        }
    }
    let app = session.SourceAppUserModelId().map(|id| app_name(&id.to_string())).unwrap_or_default();
    Some(NowPlaying { title, artist, app, playing, position, duration, art: art.clone() })
}

fn cover_art(thumbnail: &windows::Storage::Streams::IRandomAccessStreamReference) -> Option<String> {
    let stream = thumbnail.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > MAX_ART_BYTES {
        return None;
    }
    let content_type = stream.ContentType().map(|t| t.to_string()).unwrap_or_default();
    let mime = if content_type.starts_with("image/") { content_type } else { "image/png".into() };
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size as u32).ok()?.get().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(format!("data:{mime};base64,{}", base64(&bytes)))
}

/// `Spotify.exe`, `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify` → `Spotify`.
fn app_name(id: &str) -> String {
    let name = id.rsplit('!').next().unwrap_or(id);
    let name = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(name);
    let name = name.rsplit(['\\', '/']).next().unwrap_or(name);
    let mut chars = name.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn clock(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl Provider for Media {
    fn update(&mut self, out: &mut Values) {
        let now = self.shared.0.lock().ok().and_then(|s| s.now.clone());
        let mut put = |k: &str, v: String| {
            out.insert(format!("media.{k}"), v);
        };
        let Some(n) = now else {
            put("ok", String::new());
            put("playing", String::new());
            for k in ["title", "artist", "app", "art", "position", "duration", "has_time"] {
                put(k, String::new());
            }
            put("progress_frac", "0.000".into());
            return;
        };
        let frac = if n.duration > 0.0 { n.position / n.duration } else { 0.0 };
        put("ok", "true".into());
        put("playing", if n.playing { "true".into() } else { String::new() });
        put("title", escape(&n.title));
        put("artist", escape(&n.artist));
        put("app", escape(&n.app));
        put("art", n.art);
        put("has_time", if n.duration > 0.0 { "true".into() } else { String::new() });
        put("position", clock(n.position));
        put("duration", clock(n.duration));
        put("progress_frac", format!("{frac:.3}"));
    }

    fn action(&mut self, name: &str) -> bool {
        let command = match name {
            "media.toggle" => Command::Toggle,
            "media.next" => Command::Next,
            "media.previous" => Command::Previous,
            _ => return false,
        };
        let (lock, wake) = &*self.shared;
        if let Ok(mut s) = lock.lock() {
            s.command = Some(command);
            // show the change straight away instead of after the next poll
            if command == Command::Toggle {
                if let Some(now) = s.now.as_mut() {
                    now.playing = !now.playing;
                }
            }
        }
        wake.notify_all();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn friendly_app_names() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(app_name("chrome"), "Chrome");
    }

    #[test]
    fn clock_format() {
        assert_eq!(clock(84.4), "1:24");
        assert_eq!(clock(3725.0), "1:02:05");
    }
}
