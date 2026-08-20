use anyhow::{Context, Result};
use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use std::thread;
use std::time::Duration;

/// Copia al clipboard y, si auto_paste, envía Ctrl+V a la ventana activa.
pub fn deliver(text: &str, auto_paste: bool) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }

    let mut clip = Clipboard::new().context("open clipboard")?;
    // Preserve previous clipboard? For personal dictation, overwrite is OK.
    clip.set_text(text.to_string())
        .context("set clipboard text")?;

    if !auto_paste {
        return Ok(());
    }

    // Brief delay so target app sees new clipboard
    thread::sleep(Duration::from_millis(40));

    let mut enigo = Enigo::new(&Settings::default()).context("enigo init")?;
    enigo
        .key(Key::Control, Direction::Press)
        .context("ctrl press")?;
    enigo.key(Key::Unicode('v'), Direction::Click).context("v")?;
    enigo
        .key(Key::Control, Direction::Release)
        .context("ctrl release")?;

    Ok(())
}
