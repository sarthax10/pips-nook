//! Starting with Windows, through the per-user "Run" key (no admin, visible in Task Manager → Startup).

use super::registry::UserKey;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "PipsNook";

pub fn is_enabled() -> bool {
    UserKey::open(KEY).is_some_and(|k| !k.get(NAME).is_empty())
}

pub fn set(enabled: bool) -> Result<(), String> {
    let key = UserKey::open(KEY).ok_or("couldn't open the list of programs that start with Windows")?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        if !key.set(NAME, &format!("\"{}\"", exe.display()), false) {
            return Err("couldn't save the setting".into());
        }
    } else {
        key.delete(NAME);
    }
    Ok(())
}
