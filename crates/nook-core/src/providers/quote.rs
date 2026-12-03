//! `quote.*`: a small, cozy line for the day. Written for Pip's Nook, works offline,
//! and changes once a day. Long lines are split over `quote.line1` and `quote.line2`.

use windows::Win32::System::SystemInformation::GetLocalTime;

use super::Provider;
use crate::Values;
use crate::template::escape;

const LINES: &[&str] = &[
    "Small steps still get you there.",
    "Make the tea first. Then the plan.",
    "Rest is part of the work.",
    "Leave the desk a little tidier than you found it.",
    "Water the plants, water yourself.",
    "Done is a lovely word.",
    "Be gentle with the you of this morning.",
    "One more cup, one more good idea.",
    "Open a window. Let the day in.",
    "Slow is fine. Stopped is fine too.",
    "Write it down so your head can rest.",
    "Today only needs today's worries.",
    "The bug will still be there after lunch.",
    "Cozy is a kind of courage.",
    "Notice one nice thing before noon.",
    "Stretch, sip, then start.",
    "You are allowed to change the plan.",
    "Make something small and finish it.",
    "Good things take a few saves.",
    "Light a candle for the hard tasks.",
    "Let the kettle set the pace.",
    "A tidy nook makes a calm mind.",
    "Say thank you to past you.",
    "Breaks are features, not bugs.",
    "Keep one corner just for joy.",
    "Ask for help early and often.",
    "The view from a window is free.",
    "Every expert was once a beginner here.",
    "Close a tab, open a breath.",
    "Tomorrow's you will be grateful.",
    "Little and often beats big and rare.",
];

/// Wrap at roughly `width` characters, into at most two lines.
fn two_lines(text: &str, width: usize) -> (String, String) {
    if text.chars().count() <= width {
        return (text.to_string(), String::new());
    }
    let mut first = String::new();
    let mut words = text.split(' ').peekable();
    while let Some(word) = words.peek() {
        if !first.is_empty() && first.chars().count() + 1 + word.chars().count() > width {
            break;
        }
        if !first.is_empty() {
            first.push(' ');
        }
        first.push_str(word);
        words.next();
    }
    (first, words.collect::<Vec<_>>().join(" "))
}

pub struct Quote;

impl Provider for Quote {
    fn update(&mut self, out: &mut Values) {
        // SAFETY: GetLocalTime only writes the returned struct.
        let t = unsafe { GetLocalTime() };
        // a different line each day, in a stable order
        let day_number = usize::from(t.wYear) * 372 + usize::from(t.wMonth) * 31 + usize::from(t.wDay);
        let text = LINES[day_number % LINES.len()];
        let (line1, line2) = two_lines(text, 30);
        out.insert("quote.text".into(), escape(text));
        out.insert("quote.line1".into(), escape(&line1));
        out.insert("quote.line2".into(), escape(&line2));
    }
}

#[cfg(test)]
mod tests {
    use super::two_lines;

    #[test]
    fn wraps_into_two_lines() {
        assert_eq!(two_lines("short", 30), ("short".into(), String::new()));
        let (a, b) = two_lines("Leave the desk a little tidier than you found it.", 30);
        assert!(a.chars().count() <= 30 && !b.is_empty());
        assert_eq!(format!("{a} {b}"), "Leave the desk a little tidier than you found it.");
    }
}
