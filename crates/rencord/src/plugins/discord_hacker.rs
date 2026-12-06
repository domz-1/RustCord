//! Discord Hacker power-tools suite for RustCord (native Rencord plugins).
//!
//! Includes:
//! - [`DiscordExporter`]: TOON, JSON & Markdown export (single & multi-select)
//! - [`WordReact`]: blue-first emoji letter/digit word reactions with repeat fallbacks
//! - [`HideMuted`]: hide muted server channels, categories, threads & DMs
//! - [`HideMembersSidebar`]: hide the right-hand Members/Online/Activity & Active Now sidebars
//! - [`ArabicRtl`]: right-align Arabic & mixed Arabic+English prose while keeping code LTR

use crate::{Plugin, PluginMeta, SettingDef};
use serde::Serialize;
use std::collections::HashSet;

pub const EXPORTER_ID: &str = "DiscordExporter";
pub const WORD_REACT_ID: &str = "WordReact";
pub const HIDE_MUTED_ID: &str = "HideMuted";
pub const HIDE_MEMBERS_ID: &str = "HideMembersSidebar";
pub const ARABIC_RTL_ID: &str = "ArabicRtl";

pub const DEFAULT_REACT_WORD: &str = "DONE";
pub const MAX_REACTIONS_PER_MESSAGE: usize = 20;

// ---------------------------------------------------------------------------
// Rencord Plugin Definitions (all enabled by default)
// ---------------------------------------------------------------------------

pub struct DiscordExporter;

impl Plugin for DiscordExporter {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: EXPORTER_ID,
            name: "Discord Exporter (TOON / JSON / MD)",
            description: "Hover-only corner Liquid Glass dock, 1-click message Copy TOON, multi-select export, and Multi-Forward.",
            authors: &["Adham"],
            vencord_equivalent: None,
            default_enabled: true,
        }
    }
}

pub struct WordReact;

impl Plugin for WordReact {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: WORD_REACT_ID,
            name: "Word React (A+)",
            description: "React a custom word or numbers onto any message as blue-first letter/digit emojis (with repeat fallbacks).",
            authors: &["Adham"],
            vencord_equivalent: None,
            default_enabled: true,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::text(
            "word",
            "Default word",
            "Word or numbers reacted when clicking A+ (Shift+Click for instant repeat).",
            DEFAULT_REACT_WORD,
            false,
        )]
    }
}

pub struct HideMuted;

impl Plugin for HideMuted {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: HIDE_MUTED_ID,
            name: "Hide Muted Channels & DMs",
            description: "Completely hides muted server channels, muted categories, threads, and muted Direct Messages / Group DMs.",
            authors: &["Adham"],
            vencord_equivalent: None,
            default_enabled: true,
        }
    }
}

pub struct HideMembersSidebar;

impl Plugin for HideMembersSidebar {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: HIDE_MEMBERS_ID,
            name: "Hide Members & Activity Sidebar",
            description: "Hides the right-hand Members/Online/Activity sidebar and Friends Active Now column for full-width chat.",
            authors: &["Adham"],
            vencord_equivalent: None,
            default_enabled: true,
        }
    }
}

pub struct ArabicRtl;

impl Plugin for ArabicRtl {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ARABIC_RTL_ID,
            name: "Arabic RTL Alignment",
            description: "Right-aligns Arabic and mixed Arabic+English messages cleanly while keeping English and code blocks LTR.",
            authors: &["Adham"],
            vencord_equivalent: None,
            default_enabled: true,
        }
    }
}

// ---------------------------------------------------------------------------
// 1. TOON / JSON / Markdown Export
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExportMessage {
    pub id: String,
    pub author: String,
    pub time: String,
    pub link: String,
    pub reply_to: Option<String>,
    pub reactions: Option<String>,
    pub attachments: Option<Vec<String>>,
    pub content: String,
}

fn escape_toon_str(s: &str) -> String {
    if s.is_empty() {
        return "\"\"".to_string();
    }
    if s.contains(',') || s.contains('\n') || s.contains('\r') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn escape_toon_opt(opt: Option<&str>) -> String {
    match opt {
        None => "null".to_string(),
        Some(s) => escape_toon_str(s),
    }
}

fn escape_toon_attachments(opt: Option<&[String]>) -> String {
    match opt {
        None => "null".to_string(),
        Some([]) => "[]".to_string(),
        Some(list) => {
            let json = serde_json::to_string(list).unwrap_or_else(|_| "[]".into());
            format!("\"{}\"", json.replace('"', "\"\""))
        }
    }
}

/// Serializes messages into compact TOON format:
/// `[count]{id,author,time,link,reply_to,reactions,attachments,content}:`
pub fn serialize_toon(messages: &[ExportMessage]) -> String {
    if messages.is_empty() {
        return "[0]{}:".to_string();
    }
    let mut out = format!(
        "[{}]{{id,author,time,link,reply_to,reactions,attachments,content}}:",
        messages.len()
    );
    for m in messages {
        out.push('\n');
        out.push_str(&escape_toon_str(&m.id));
        out.push(',');
        out.push_str(&escape_toon_str(&m.author));
        out.push(',');
        out.push_str(&escape_toon_str(&m.time));
        out.push(',');
        out.push_str(&escape_toon_str(&m.link));
        out.push(',');
        out.push_str(&escape_toon_opt(m.reply_to.as_deref()));
        out.push(',');
        out.push_str(&escape_toon_opt(m.reactions.as_deref()));
        out.push(',');
        out.push_str(&escape_toon_attachments(m.attachments.as_deref()));
        out.push(',');
        out.push_str(&escape_toon_str(&m.content));
    }
    out
}

pub fn serialize_json(messages: &[ExportMessage]) -> String {
    serde_json::to_string_pretty(messages).unwrap_or_else(|_| "[]".to_string())
}

pub fn format_markdown(messages: &[ExportMessage]) -> String {
    messages
        .iter()
        .map(|m| {
            let mut parts = vec![format!("### [{}]({}) - *{}*", m.author, m.link, m.time)];
            if let Some(reply) = &m.reply_to {
                parts.push(format!("> Replying to {reply}"));
            }
            if !m.content.is_empty() {
                parts.push(m.content.clone());
            }
            if let Some(atts) = &m.attachments {
                if !atts.is_empty() {
                    let md_atts = atts
                        .iter()
                        .map(|u| format!("![attachment]({u})"))
                        .collect::<Vec<_>>()
                        .join("\n");
                    parts.push(md_atts);
                }
            }
            if let Some(rx) = &m.reactions {
                parts.push(format!("*Reactions:* {rx}"));
            }
            format!("{}\n", parts.join("\n"))
        })
        .collect::<Vec<_>>()
        .join("\n---\n\n")
}

// ---------------------------------------------------------------------------
// 2. Word React (blue-first letters & digits with repeat fallbacks)
// ---------------------------------------------------------------------------

fn normalize_arabic_digit(c: char) -> char {
    match c {
        '٠' => '0',
        '١' => '1',
        '٢' => '2',
        '٣' => '3',
        '٤' => '4',
        '٥' => '5',
        '٦' => '6',
        '٧' => '7',
        '٨' => '8',
        '٩' => '9',
        _ => c,
    }
}

fn char_emoji_candidates(ch: char) -> Option<&'static [&'static str]> {
    match ch.to_ascii_uppercase() {
        'A' => Some(&["\u{1F1E6}", "\u{1F170}\u{FE0F}"]),
        'B' => Some(&["\u{1F1E7}", "\u{1F171}\u{FE0F}"]),
        'C' => Some(&["\u{1F1E8}", "\u{00A9}\u{FE0F}"]),
        'D' => Some(&["\u{1F1E9}"]),
        'E' => Some(&["\u{1F1EA}", "3\u{FE0F}\u{20E3}"]),
        'F' => Some(&["\u{1F1EB}"]),
        'G' => Some(&["\u{1F1EC}"]),
        'H' => Some(&["\u{1F1ED}", "\u{2653}"]),
        'I' => Some(&["\u{1F1EE}", "\u{2139}\u{FE0F}", "1\u{FE0F}\u{20E3}"]),
        'J' => Some(&["\u{1F1EF}"]),
        'K' => Some(&["\u{1F1F0}"]),
        'L' => Some(&["\u{1F1F1}"]),
        'M' => Some(&["\u{1F1F2}", "\u{24C2}\u{FE0F}"]),
        'N' => Some(&["\u{1F1F3}"]),
        'O' => Some(&["\u{1F1F4}", "0\u{FE0F}\u{20E3}", "\u{1F17E}\u{FE0F}", "\u{2B55}"]),
        'P' => Some(&["\u{1F1F5}", "\u{1F17F}\u{FE0F}"]),
        'Q' => Some(&["\u{1F1F6}"]),
        'R' => Some(&["\u{1F1F7}", "\u{00AE}\u{FE0F}"]),
        'S' => Some(&["\u{1F1F8}", "5\u{FE0F}\u{20E3}", "\u{1F4B2}"]),
        'T' => Some(&["\u{1F1F9}", "\u{271D}\u{FE0F}"]),
        'U' => Some(&["\u{1F1FA}"]),
        'V' => Some(&["\u{1F1FB}", "\u{270C}\u{FE0F}"]),
        'W' => Some(&["\u{1F1FC}"]),
        'X' => Some(&["\u{1F1FD}", "\u{274C}", "\u{2716}\u{FE0F}"]),
        'Y' => Some(&["\u{1F1FE}"]),
        'Z' => Some(&["\u{1F1FF}", "\u{1F4A4}"]),

        '0' => Some(&["0\u{FE0F}\u{20E3}", "\u{1F1F4}", "\u{1F17E}\u{FE0F}", "\u{2B55}"]),
        '1' => Some(&["1\u{FE0F}\u{20E3}", "\u{1F1EE}", "\u{2139}\u{FE0F}", "\u{261D}\u{FE0F}"]),
        '2' => Some(&["2\u{FE0F}\u{20E3}", "\u{270C}\u{FE0F}"]),
        '3' => Some(&["3\u{FE0F}\u{20E3}"]),
        '4' => Some(&["4\u{FE0F}\u{20E3}"]),
        '5' => Some(&["5\u{FE0F}\u{20E3}"]),
        '6' => Some(&["6\u{FE0F}\u{20E3}"]),
        '7' => Some(&["7\u{FE0F}\u{20E3}"]),
        '8' => Some(&["8\u{FE0F}\u{20E3}", "\u{1F3B1}"]),
        '9' => Some(&["9\u{FE0F}\u{20E3}"]),

        '!' => Some(&["\u{2757}", "\u{2755}", "\u{203C}\u{FE0F}"]),
        '?' => Some(&["\u{2753}", "\u{2754}"]),
        '#' => Some(&["#\u{FE0F}\u{20E3}"]),
        '*' => Some(&["*\u{FE0F}\u{20E3}"]),
        '+' => Some(&["\u{2795}"]),
        '-' => Some(&["\u{2796}"]),
        '$' => Some(&["\u{1F4B2}"]),
        _ => None,
    }
}

fn is_direct_emoji_scalar(c: char) -> bool {
    let u = c as u32;
    matches!(
        u,
        0x2600..=0x27BF | 0x1F300..=0x1FAFF
    )
}

/// Converts any word/digits/symbols/direct emojis into a deduplicated, ordered
/// list of Discord reaction emojis (blue-first, with visual fallbacks on repeats).
pub fn word_to_reaction_emojis(word: &str) -> Vec<String> {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let mut used = HashSet::<String>::new();
    let mut out = Vec::<String>::new();
    let chars: Vec<char> = trimmed.chars().collect();
    let mut i = 0;

    while i < chars.len() && out.len() < MAX_REACTIONS_PER_MESSAGE {
        let ch = normalize_arabic_digit(chars[i]);
        i += 1;

        if ch.is_whitespace() || ch == '\u{FE0F}' || ch == '\u{200D}' {
            continue;
        }

        if let Some(candidates) = char_emoji_candidates(ch) {
            if let Some(&pick) = candidates.iter().find(|&&e| !used.contains(e)) {
                used.insert(pick.to_string());
                out.push(pick.to_string());
            }
            continue;
        }

        // Preserve direct Unicode emojis (with optional FE0F / ZWJ continuations)
        if is_direct_emoji_scalar(ch) {
            let mut seq = String::new();
            seq.push(ch);
            while i < chars.len() {
                let next = chars[i];
                if next == '\u{FE0F}' || next == '\u{200D}' || matches!(next as u32, 0x1F3FB..=0x1F3FF) {
                    seq.push(next);
                    i += 1;
                    if next == '\u{200D}' && i < chars.len() {
                        seq.push(chars[i]);
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            if used.insert(seq.clone()) {
                out.push(seq);
            }
        }
    }

    out
}

// ---------------------------------------------------------------------------
// 3. Arabic RTL Detection
// ---------------------------------------------------------------------------

pub fn is_arabic_char(c: char) -> bool {
    matches!(
        c as u32,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
    )
}

/// Returns `true` when a message line or paragraph should align right (RTL):
/// handles leading `@mentions` / `<@id>` mentions, URLs, and mixed Arabic+English prose.
pub fn is_arabic_message_text(raw: &str) -> bool {
    if raw.is_empty() {
        return false;
    }

    let mut arabic_count = 0usize;
    let mut latin_count = 0usize;
    let mut first_strong_is_arabic: Option<bool> = None;

    for token in raw.split_whitespace() {
        // Ignore URLs and Discord mention/emoji tokens when measuring prose direction
        if token.starts_with("http://")
            || token.starts_with("https://")
            || token.starts_with("<@")
            || token.starts_with("<#")
            || token.starts_with("<:")
            || token.starts_with("<a:")
            || token.starts_with('@')
        {
            continue;
        }
        for ch in token.chars() {
            if is_arabic_char(ch) {
                arabic_count += 1;
                if first_strong_is_arabic.is_none() {
                    first_strong_is_arabic = Some(true);
                }
            } else if ch.is_ascii_alphabetic() {
                latin_count += 1;
                if first_strong_is_arabic.is_none() {
                    first_strong_is_arabic = Some(false);
                }
            }
        }
    }

    if arabic_count == 0 {
        return false;
    }
    if first_strong_is_arabic == Some(true) {
        return true;
    }
    (arabic_count * 4) >= (arabic_count + latin_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toon_serializes_arabic_and_attachments() {
        let msgs = vec![ExportMessage {
            id: "134567890123456789".into(),
            author: "Adham".into(),
            time: "2026-12-06T09:00:00Z".into(),
            link: "https://discord.com/channels/1/2/134567890123456789".into(),
            reply_to: Some("Raneem: bug, fixed".into()),
            reactions: Some("👍 2".into()),
            attachments: Some(vec!["https://cdn.discordapp.com/a.png".into()]),
            content: "تمام هراجع الكود".into(),
        }];
        let toon = serialize_toon(&msgs);
        assert!(toon.starts_with("[1]{id,author,time,link,reply_to,reactions,attachments,content}:\n"));
        assert!(toon.contains("\"Raneem: bug, fixed\""));
        assert!(toon.contains("تمام هراجع الكود"));
    }

    #[test]
    fn markdown_includes_reply_attachments_and_reactions() {
        let msgs = vec![ExportMessage {
            id: "1".into(),
            author: "Adham".into(),
            time: "2026-12-06".into(),
            link: "https://discord.com/channels/1/2/1".into(),
            reply_to: Some("Ameen: check".into()),
            reactions: Some("🔥 1".into()),
            attachments: Some(vec!["https://cdn.discordapp.com/x.png".into()]),
            content: "done".into(),
        }];
        let md = format_markdown(&msgs);
        assert!(md.contains("### [Adham](https://discord.com/channels/1/2/1)"));
        assert!(md.contains("> Replying to Ameen: check"));
        assert!(md.contains("![attachment](https://cdn.discordapp.com/x.png)"));
        assert!(md.contains("*Reactions:* 🔥 1"));
    }

    #[test]
    fn word_react_blue_first_with_fallbacks_and_arabic_digits() {
        assert_eq!(word_to_reaction_emojis("BOOK"), vec!["\u{1F1E7}", "\u{1F1F4}", "0\u{FE0F}\u{20E3}", "\u{1F1F0}"]);
        assert_eq!(word_to_reaction_emojis("A٧A"), vec!["\u{1F1E6}", "7\u{FE0F}\u{20E3}", "\u{1F170}\u{FE0F}"]);
        assert_eq!(word_to_reaction_emojis("OOO"), vec!["\u{1F1F4}", "0\u{FE0F}\u{20E3}", "\u{1F17E}\u{FE0F}"]);
        assert_eq!(word_to_reaction_emojis("GG! 🔥"), vec!["\u{1F1EC}", "\u{2757}", "🔥"]);
        assert!(word_to_reaction_emojis("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789").len() <= MAX_REACTIONS_PER_MESSAGE);
    }

    #[test]
    fn arabic_rtl_detects_mixed_prose_and_keeps_english_ltr() {
        assert!(is_arabic_message_text("بنيت ال software factory الخاص بيا"));
        assert!(is_arabic_message_text("<@12345> للناس اللي شغالة على HeidiSQL"));
        assert!(!is_arabic_message_text("Fixed the deployment pipeline #42"));
        assert!(!is_arabic_message_text("https://github.com/ameenmv/software-factory"));
    }
}
