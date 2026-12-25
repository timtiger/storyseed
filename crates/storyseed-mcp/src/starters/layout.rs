//! Slot metadata belongs to bundled recipes. Output is ordinary replayable text.
use anyhow::{ensure, Context, Result};
use storyseed_core::Canvas;
use serde_json::{json, Value};

// Find a balanced break without separating ASCII words or stranding punctuation.
pub(super) fn split_balanced(
    text: &str,
    max_width: f32,
    measure: impl Fn(&str) -> f32,
) -> Option<(&str, &str)> {
    let mut breaks = Vec::new();
    let mut clauses = Vec::new();
    for (idx, _) in text.char_indices().skip(1) {
        let (left, right) = text.split_at(idx);
        let (a, b) = (left.trim_end(), right.trim_start());
        let (Some(end), Some(start)) = (a.chars().next_back(), b.chars().next()) else {
            continue;
        };
        if "，。！？；：、》」】）…’”.,!?:;)]".contains(start)
            || "《「【（‘“([".contains(end)
            || (a == left
                && b == right
                && end.is_ascii_alphanumeric()
                && start.is_ascii_alphanumeric())
        {
            continue;
        }
        if "，。！？；：、,!?;:".contains(end) {
            clauses.push((a, b));
        }
        breaks.push((a, b));
    }
    // Left advances increase while right advances decrease. Measure just
    // the candidates around the crossing, even for long rejected inputs.
    let width = |(a, b): &(&str, &str)| measure(a).max(measure(b));
    let best_index = |options: &[(&str, &str)]| {
        let mid = options.partition_point(|(a, b)| measure(a) < measure(b));
        (mid.saturating_sub(1)..(mid + 1).min(options.len()))
            .min_by(|&a, &b| width(&options[a]).total_cmp(&width(&options[b])))
    };
    let best = breaks[best_index(&breaks)?];
    // Prefer a complete clause when it costs at most 20% extra width.
    if let Some(index) = best_index(&clauses) {
        let pair = clauses[index];
        if width(&pair) <= max_width.min(1.2 * width(&best)) {
            return Some(pair);
        }
    }
    Some(best)
}

pub(super) fn fit(
    command: &mut Value,
    key: &str,
    text: &str,
    width: f32,
    two_lines: Option<[u32; 2]>,
) -> Result<Option<Value>> {
    ensure!(
        text.len() <= 1024 && !text.chars().any(|c| c.is_control() && c != '\n'),
        "starter_text.{key} contains control characters or exceeds 1024 bytes"
    );
    let size = command["font_size"].as_f64().context("slot font size")? as f32;
    let bold = command["font_weight"] == "bold";
    let measure = |s: &str| Canvas::measure_text_width_str(s, size, bold);
    let fit_size = |length: f32| (size * width / length.max(width)).floor() as u32;
    let single = fit_size(measure(text));
    let explicit = text.split_once('\n');
    if let Some((a, b)) = explicit {
        ensure!(
            two_lines.is_some()
                && !a.trim().is_empty()
                && !b.trim().is_empty()
                && !b.contains('\n'),
            "starter_text.{key} needs two non-empty lines in a two-line field"
        );
    }
    if let Some([center, limit]) = two_lines {
        // Avoid splitting mildly long labels when a single line is still legible.
        if explicit.is_some() || (single as f32) < size * 0.68 {
            if let Some((a, b)) =
                explicit.or_else(|| split_balanced(text, size * width / 14., measure))
            {
                let px = fit_size(measure(a).max(measure(b))).min(limit);
                if px >= 14 && (explicit.is_some() || px > single) {
                    command["text"] = json!(a);
                    command["font_size"] = json!(px);
                    command["y"] = json!(center - (px * 26 / 100));
                    let mut next = command.clone();
                    next["text"] = json!(b);
                    next["y"] = json!(center + (px * 94 / 100));
                    return Ok(Some(next));
                }
            }
        }
    }
    ensure!(explicit.is_none() && single >= 14, "starter_text.{key} too wide for {width}px at 14px. Shorten it or edit the steps from help.");
    command["font_size"] = json!(single);
    command["text"] = json!(text);
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_respects_punctuation_and_latin_words() {
        let count = |s: &str| s.chars().count() as f32;
        assert_eq!(
            split_balanced(
                "跟着自然向导去海边，在灯塔下记录秋天的第一群候鸟",
                16.,
                count
            ),
            Some(("跟着自然向导去海边，", "在灯塔下记录秋天的第一群候鸟"))
        );
        assert_eq!(
            split_balanced("今天出发，明天回家", 100., count),
            Some(("今天出发，", "明天回家"))
        );
        assert_eq!(
            split_balanced("North Pier", 100., count),
            Some(("North", "Pier"))
        );
        assert!(split_balanced("StorySeed", 100., count).is_none());
    }
}
