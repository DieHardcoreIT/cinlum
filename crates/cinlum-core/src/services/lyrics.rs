use crate::models::LyricsLine;
use regex::Regex;

/// Parses both synced LRC lyrics (`[mm:ss.xx] Line`) and plain text lyrics.
pub fn parse_lyrics(input: &str) -> Vec<LyricsLine> {
    let re = Regex::new(r"^\[(\d{1,2}):(\d{2})(?:\.(\d{1,3}))?\]\s*(.*)$").unwrap();
    let mut lines = Vec::new();
    for raw_line in input.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(caps) = re.captures(trimmed) {
            let mins: i64 = caps[1].parse().unwrap_or(0);
            let secs: i64 = caps[2].parse().unwrap_or(0);
            let frac_ms: i64 = caps
                .get(3)
                .map(|m| {
                    let s = m.as_str();
                    match s.len() {
                        1 => s.parse::<i64>().unwrap_or(0) * 100,
                        2 => s.parse::<i64>().unwrap_or(0) * 10,
                        _ => s[..3].parse::<i64>().unwrap_or(0),
                    }
                })
                .unwrap_or(0);
            let text = caps[4].trim().to_string();
            lines.push(LyricsLine {
                timestamp_ms: Some((mins * 60 + secs) * 1000 + frac_ms),
                text,
            });
        } else if !trimmed.starts_with('[') {
            lines.push(LyricsLine {
                timestamp_ms: None,
                text: trimmed.to_string(),
            });
        }
    }
    lines
}
