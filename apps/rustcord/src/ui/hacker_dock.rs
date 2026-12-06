//! Discord Hacker UI overlays for RustCord:
//! - Hover-only translucent Liquid Glass corner dot -> expandable Exporter / Toggles dock
//! - Inline Liquid Glass Word React (`A+`) popover anchored to a message
//! - TOON / JSON / Markdown export builders & Word React dispatcher

use crate::app::RustCord;
use crate::backend::Command;
use discord::model::{Id, Message};
use eframe::egui::{
    self, pos2, vec2, Align2, Button, Color32, CursorIcon, FontId, Frame, Key, Margin, Order, Pos2,
    Rect, RichText, Rounding, Sense, Stroke, TextEdit, Ui,
};
use rencord::plugins::discord_hacker::{
    self as dh, ExportMessage, ARABIC_RTL_ID, DEFAULT_REACT_WORD, EXPORTER_ID, HIDE_MEMBERS_ID,
    HIDE_MUTED_ID, WORD_REACT_ID,
};
use rencord::SettingValue;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Toon,
    Json,
    Markdown,
}

#[derive(Clone, Debug)]
pub struct WordReactPopover {
    pub channel: Id,
    pub msg: Id,
    pub pos: Pos2,
    pub draft: String,
    pub opened_frame: u64,
    pub focused_once: bool,
}

#[derive(Default)]
pub struct HackerDockState {
    pub open: bool,
    pub last_hovered: Option<Instant>,
    pub word_draft: String,
    pub word_synced: bool,
    pub react_popover: Option<WordReactPopover>,
}

const HOVER_CLOSE_GRACE: Duration = Duration::from_millis(240);

fn smoked_glass_frame() -> Frame {
    Frame::none()
        .fill(Color32::from_rgba_unmultiplied(14, 17, 26, 228))
        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 56)))
        .rounding(Rounding::same(18.0))
        .inner_margin(Margin::symmetric(13.0, 12.0))
        .shadow(egui::epaint::Shadow {
            offset: vec2(0.0, 12.0),
            blur: 32.0,
            spread: 0.0,
            color: Color32::from_black_alpha(150),
        })
}

fn glass_toggle_row(ui: &mut Ui, label: &str, value: bool) -> Option<bool> {
    let mut toggled = None;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let bg = if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
    };
    ui.painter().rect(
        rect,
        Rounding::same(10.0),
        bg,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
    );
    ui.painter().text(
        pos2(rect.left() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        Color32::from_rgba_unmultiplied(255, 255, 255, 224),
    );

    // iOS-style Liquid Glass switch track & knob
    let sw = Rect::from_center_size(pos2(rect.right() - 24.0, rect.center().y), vec2(32.0, 18.0));
    let track_fill = if value {
        Color32::from_rgba_unmultiplied(108, 146, 255, 225)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 38)
    };
    ui.painter().rect(
        sw,
        Rounding::same(9.0),
        track_fill,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 68)),
    );
    let knob_x = if value { sw.right() - 9.0 } else { sw.left() + 9.0 };
    ui.painter().circle_filled(pos2(knob_x, sw.center().y), 6.5, Color32::WHITE);

    if resp.clicked() {
        toggled = Some(!value);
    }
    toggled
}

impl RustCord {
    pub fn current_react_word(&self) -> String {
        self.rencord
            .entry_by_id(WORD_REACT_ID)
            .map(|e| e.settings.text("word").to_string())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_REACT_WORD.to_string())
    }

    pub fn build_export_message(&self, m: &Message) -> ExportMessage {
        let guild_part = self
            .store
            .channels
            .get(&m.channel_id)
            .and_then(|c| c.guild_id)
            .or(m.guild_id)
            .map(|g| g.to_string())
            .unwrap_or_else(|| "@me".to_string());
        let link = format!("https://discord.com/channels/{guild_part}/{}/{}", m.channel_id, m.id);

        let reply_to = m
            .referenced_message
            .as_deref()
            .or_else(|| {
                m.message_reference
                    .as_ref()
                    .and_then(|r| r.message_id)
                    .and_then(|id| self.store.message(m.channel_id, id))
            })
            .map(|r| format!("{}: {}", self.author_name(r), r.content.trim()));

        let reactions = if m.reactions.is_empty() {
            None
        } else {
            let list: Vec<String> = m
                .reactions
                .iter()
                .filter_map(|r| {
                    let name = r.emoji.name.as_deref()?;
                    let sym = if r.emoji.id.is_some() { format!(":{name}:") } else { name.to_string() };
                    Some(format!("{sym} {}", r.count))
                })
                .collect();
            (!list.is_empty()).then(|| list.join(", "))
        };

        let mut attachments: Vec<String> = m.attachments.iter().map(|a| a.url.clone()).collect();
        for snap in &m.message_snapshots {
            for a in &snap.message.attachments {
                if !attachments.contains(&a.url) {
                    attachments.push(a.url.clone());
                }
            }
        }

        let mut content = m.content.trim().to_string();
        if content.is_empty() && !m.message_snapshots.is_empty() {
            content = m
                .message_snapshots
                .iter()
                .map(|s| s.message.content.trim())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
        }

        ExportMessage {
            id: m.id.to_string(),
            author: self.author_name(m),
            time: m.timestamp.clone(),
            link,
            reply_to,
            reactions,
            attachments: (!attachments.is_empty()).then_some(attachments),
            content,
        }
    }

    pub fn collect_export_messages(&self, ch: Id, selected_only: bool) -> (Vec<ExportMessage>, bool) {
        let has_selected = self.picked_msgs.0 == ch && !self.picked_msgs.1.is_empty();
        let use_selected = selected_only || has_selected;
        let Some(cm) = self.store.messages.get(&ch) else {
            return (Vec::new(), use_selected);
        };
        let mut msgs: Vec<&Message> = if use_selected {
            cm.list.iter().filter(|m| self.picked_msgs.1.contains(&m.id)).collect()
        } else {
            cm.list.iter().collect()
        };
        msgs.sort_by_key(|m| m.id);
        (msgs.into_iter().map(|m| self.build_export_message(m)).collect(), use_selected)
    }

    pub fn copy_channel_export(&mut self, ch: Id, format: ExportFormat) {
        let (messages, used_selected) = self.collect_export_messages(ch, false);
        if messages.is_empty() {
            self.toast("No messages found", true);
            return;
        }
        let (payload, label) = match format {
            ExportFormat::Toon => (dh::serialize_toon(&messages), "TOON"),
            ExportFormat::Json => (dh::serialize_json(&messages), "JSON"),
            ExportFormat::Markdown => (dh::format_markdown(&messages), "Markdown"),
        };
        self.ctx.copy_text(payload);
        let scope = if used_selected { "selected" } else { "visible" };
        self.toast(format!("Copied {} {scope} as {label}", messages.len()), false);
    }

    pub fn copy_single_message_toon(&mut self, channel: Id, msg_id: Id) {
        let Some(msg) = self.store.message(channel, msg_id).cloned() else {
            self.toast("Message not found", true);
            return;
        };
        let exported = vec![self.build_export_message(&msg)];
        self.ctx.copy_text(dh::serialize_toon(&exported));
        self.toast("Copied message as TOON", false);
    }

    pub fn trigger_word_react(&mut self, channel: Id, msg: Id, word: &str) {
        let trimmed = word.trim();
        let emojis = dh::word_to_reaction_emojis(trimmed);
        if emojis.is_empty() {
            self.toast("Type letters or numbers for Word React", true);
            return;
        }
        // Persist latest word to Rencord settings
        self.rencord.set_setting_by_id(WORD_REACT_ID, "word", SettingValue::Text(trimmed.to_string()));
        self.hacker_dock.word_draft = trimmed.to_string();
        self.hacker_dock.word_synced = true;

        let count = emojis.len();
        self.backend.send(Command::ReactBatch { channel, msg, emojis });
        self.toast(format!("Reacting \"{trimmed}\" ({count})..."), false);
    }

    pub fn open_word_react_popover(&mut self, channel: Id, msg: Id, pos: Pos2) {
        let word = self.current_react_word();
        self.hacker_dock.react_popover = Some(WordReactPopover {
            channel,
            msg,
            pos,
            draft: word,
            opened_frame: self.ctx.cumulative_pass_nr(),
            focused_once: false,
        });
    }

    /// Floating inline Liquid Glass Word React (`A+`) popover right beside the message.
    pub(crate) fn word_react_popover_ui(&mut self, ctx: &egui::Context) {
        let Some(mut pop) = self.hacker_dock.react_popover.take() else { return };

        let screen = ctx.screen_rect();
        let pop_w = 264.0;
        let pop_h = 104.0;
        let x = (pop.pos.x - pop_w + 24.0).clamp(screen.left() + 12.0, (screen.right() - pop_w - 12.0).max(12.0));
        let y = if pop.pos.y - pop_h - 8.0 > screen.top() + 12.0 {
            pop.pos.y - pop_h - 8.0
        } else {
            (pop.pos.y + 36.0).min(screen.bottom() - pop_h - 12.0)
        };

        let mut submit = false;
        let mut cancel = false;

        let area = egui::Area::new(egui::Id::new("dce_word_react_popover"))
            .order(Order::Foreground)
            .fixed_pos(pos2(x, y))
            .show(ctx, |ui| {
                smoked_glass_frame().show(ui, |ui| {
                    ui.set_width(pop_w - 26.0);
                    ui.spacing_mut().item_spacing.y = 7.0;

                    let emojis = dh::word_to_reaction_emojis(&pop.draft);
                    let preview = if emojis.is_empty() { "—".to_string() } else { emojis.join(" ") };

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Word React").size(12.0).strong().color(Color32::WHITE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(preview).size(12.5).color(Color32::from_rgb(220, 232, 255)));
                        });
                    });

                    ui.horizontal(|ui| {
                        let input_id = egui::Id::new("dce_word_react_popover_input");
                        let resp = ui.add(
                            TextEdit::singleline(&mut pop.draft)
                                .id(input_id)
                                .hint_text("Type word or numbers...")
                                .desired_width(ui.available_width() - 64.0)
                                .char_limit(24)
                                .margin(vec2(8.0, 6.0)),
                        );
                        if !pop.focused_once {
                            resp.request_focus();
                            pop.focused_once = true;
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            submit = true;
                        }
                        if ui.input(|i| i.key_pressed(Key::Enter)) && resp.has_focus() {
                            submit = true;
                        }
                        if ui.input(|i| i.key_pressed(Key::Escape)) {
                            cancel = true;
                        }
                        let btn = ui.add_enabled(
                            !emojis.is_empty(),
                            Button::new(RichText::new("React").size(12.0).color(Color32::WHITE))
                                .fill(Color32::from_rgba_unmultiplied(217, 119, 6, 210))
                                .rounding(Rounding::same(8.0))
                                .min_size(vec2(56.0, 28.0)),
                        );
                        if btn.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            submit = true;
                        }
                    });

                    ui.label(
                        RichText::new("Enter to send · Esc to close")
                            .size(10.0)
                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
                    );
                });
            });

        let fresh = ctx.cumulative_pass_nr() <= pop.opened_frame + 1;
        let outside = !fresh && super::pressed_outside(ctx, area.response.rect);

        if submit {
            let word = pop.draft.trim().to_string();
            if !word.is_empty() {
                self.trigger_word_react(pop.channel, pop.msg, &word);
            }
            return;
        }
        if cancel || outside {
            return;
        }
        self.hacker_dock.react_popover = Some(pop);
    }

    /// Hover-only Liquid Glass corner dot -> expandable panel (bottom-right).
    pub(crate) fn hacker_dock_ui(&mut self, ctx: &egui::Context) {
        if self.rencord.enabled(EXPORTER_ID).is_none() {
            return;
        }
        if !self.hacker_dock.word_synced {
            self.hacker_dock.word_draft = self.current_react_word();
            self.hacker_dock.word_synced = true;
        }

        let ch = self.current_channel;
        let selected_count = ch
            .filter(|c| self.picked_msgs.0 == *c)
            .map(|_| self.picked_msgs.1.len())
            .unwrap_or(0);

        let hide_muted = self.rencord.enabled(HIDE_MUTED_ID).is_some();
        let hide_members = self.rencord.enabled(HIDE_MEMBERS_ID).is_some();
        let rtl_arabic = self.rencord.enabled(ARABIC_RTL_ID).is_some();

        let screen = ctx.screen_rect();
        let dot_size = if selected_count > 0 { vec2(26.0, 22.0) } else { vec2(14.0, 14.0) };
        let dot_hit_pad = 10.0;
        let dot_rect = Rect::from_min_size(
            pos2(screen.right() - 18.0 - dot_size.x, screen.bottom() - 18.0 - dot_size.y),
            dot_size,
        );
        let dot_hit_rect = dot_rect.expand(dot_hit_pad);

        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let on_dot = pointer.is_some_and(|p| dot_hit_rect.contains(p));

        let word_input_id = egui::Id::new("dce_dock_word_input");
        let input_focused = ctx.memory(|m| m.focused() == Some(word_input_id));

        if on_dot || input_focused {
            self.hacker_dock.open = true;
            self.hacker_dock.last_hovered = Some(Instant::now());
        }

        let mut panel_hovered = false;
        let mut copy_req: Option<ExportFormat> = None;
        let mut forward_req = false;
        let mut clear_req = false;
        let mut toggle_muted: Option<bool> = None;
        let mut toggle_members: Option<bool> = None;
        let mut toggle_rtl: Option<bool> = None;
        let mut word_changed: Option<String> = None;
        let mut zoom_delta: f32 = 0.0;

        // Expanded Liquid Glass Panel (visible ONLY while hovered/focused)
        if self.hacker_dock.open {
            let panel_w = 248.0;
            let panel_anchor = pos2(screen.right() - 18.0, dot_rect.top() - 10.0);
            let panel_area = egui::Area::new(egui::Id::new("dce_liquid_glass_panel"))
                .order(Order::Foreground)
                .pivot(Align2::RIGHT_BOTTOM)
                .fixed_pos(panel_anchor)
                .show(ctx, |ui| {
                    smoked_glass_frame().show(ui, |ui| {
                        ui.set_width(panel_w - 26.0);
                        ui.spacing_mut().item_spacing.y = 8.0;

                        // Header row
                        ui.horizontal(|ui| {
                            let (orb, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                            ui.painter().circle_filled(orb.center(), 4.5, Color32::from_rgb(138, 180, 255));
                            ui.label(RichText::new("Exporter").size(13.0).strong().color(Color32::WHITE));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if selected_count > 0 {
                                    let clr = ui.add(
                                        Button::new(RichText::new("Clear").size(10.5).color(Color32::from_rgb(255, 214, 218)))
                                            .fill(Color32::from_rgba_unmultiplied(255, 110, 124, 48))
                                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 148, 156, 85)))
                                            .rounding(Rounding::same(99.0))
                                            .min_size(vec2(42.0, 20.0)),
                                    );
                                    if clr.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                        clear_req = true;
                                    }
                                }
                                let badge_txt = if selected_count > 0 {
                                    format!("{selected_count} selected")
                                } else {
                                    "All visible".to_string()
                                };
                                let badge_fill = if selected_count > 0 {
                                    Color32::from_rgba_unmultiplied(112, 148, 255, 86)
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 24)
                                };
                                Frame::none()
                                    .fill(badge_fill)
                                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 44)))
                                    .rounding(Rounding::same(99.0))
                                    .inner_margin(Margin::symmetric(8.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(badge_txt).size(10.5).color(Color32::WHITE));
                                    });
                            });
                        });

                        // Forward Selected button
                        let fwd_ready = selected_count > 0 && ch.is_some();
                        let fwd_label = if selected_count > 0 {
                            format!("Forward Selected ({selected_count})")
                        } else {
                            "Forward Selected".to_string()
                        };
                        let fwd_btn = ui.add_enabled(
                            fwd_ready,
                            Button::new(RichText::new(fwd_label).size(12.0).strong().color(Color32::WHITE))
                                .fill(if fwd_ready {
                                    Color32::from_rgba_unmultiplied(56, 178, 168, 92)
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 16)
                                })
                                .stroke(Stroke::new(
                                    1.0,
                                    if fwd_ready {
                                        Color32::from_rgba_unmultiplied(154, 240, 220, 128)
                                    } else {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 34)
                                    },
                                ))
                                .rounding(Rounding::same(11.0))
                                .min_size(vec2(ui.available_width(), 32.0)),
                        );
                        if fwd_btn.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            forward_req = true;
                        }

                        // Copy TOON primary button
                        let toon_btn = ui.add_enabled(
                            ch.is_some(),
                            Button::new(RichText::new("Copy TOON (LLM)").size(12.0).strong().color(Color32::WHITE))
                                .fill(Color32::from_rgba_unmultiplied(108, 140, 255, 92))
                                .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(186, 214, 255, 110)))
                                .rounding(Rounding::same(11.0))
                                .min_size(vec2(ui.available_width(), 32.0)),
                        );
                        if toon_btn.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            copy_req = Some(ExportFormat::Toon);
                        }

                        // JSON + MD row
                        ui.columns(2, |cols| {
                            let json_btn = cols[0].add_enabled(
                                ch.is_some(),
                                Button::new(RichText::new("{ } JSON").size(11.5).color(Color32::WHITE))
                                    .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 22))
                                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 42)))
                                    .rounding(Rounding::same(10.0))
                                    .min_size(vec2(cols[0].available_width(), 29.0)),
                            );
                            if json_btn.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                copy_req = Some(ExportFormat::Json);
                            }

                            let md_btn = cols[1].add_enabled(
                                ch.is_some(),
                                Button::new(RichText::new("MD").size(11.5).color(Color32::WHITE))
                                    .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 22))
                                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 42)))
                                    .rounding(Rounding::same(10.0))
                                    .min_size(vec2(cols[1].available_width(), 29.0)),
                            );
                            if md_btn.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                copy_req = Some(ExportFormat::Markdown);
                            }
                        });

                        // Word React customizer
                        Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 14))
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30)))
                            .rounding(Rounding::same(11.0))
                            .inner_margin(Margin::symmetric(9.0, 7.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let emojis = dh::word_to_reaction_emojis(&self.hacker_dock.word_draft);
                                let preview = if emojis.is_empty() { "—".to_string() } else { emojis.join(" ") };
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Word React").size(11.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, 200)));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(RichText::new(preview).size(11.5).color(Color32::WHITE));
                                    });
                                });
                                ui.add_space(4.0);
                                let edit = ui.add(
                                    TextEdit::singleline(&mut self.hacker_dock.word_draft)
                                        .id(word_input_id)
                                        .hint_text("e.g. DONE, A7A, 100")
                                        .desired_width(ui.available_width())
                                        .char_limit(24)
                                        .margin(vec2(7.0, 5.0)),
                                );
                                if edit.changed() {
                                    word_changed = Some(self.hacker_dock.word_draft.clone());
                                }
                            });

                        // 3 Synced Toggles
                        ui.spacing_mut().item_spacing.y = 5.0;
                        toggle_muted = glass_toggle_row(ui, "Hide muted", hide_muted);
                        toggle_members = glass_toggle_row(ui, "Hide members & activity", hide_members);
                        toggle_rtl = glass_toggle_row(ui, "Arabic RTL", rtl_arabic);

                        // Quick Zoom control (- / 125% / +)
                        Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 14))
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30)))
                            .rounding(Rounding::same(10.0))
                            .inner_margin(Margin::symmetric(10.0, 4.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Zoom")
                                            .size(11.5)
                                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 224)),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let plus = ui.add(
                                            Button::new(RichText::new("+").size(12.0).color(Color32::WHITE))
                                                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 24))
                                                .rounding(Rounding::same(6.0))
                                                .min_size(vec2(22.0, 20.0)),
                                        );
                                        if plus.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                            zoom_delta = 0.1;
                                        }
                                        let pct = format!("{}%", (self.prefs.zoom * 100.0).round() as i32);
                                        ui.label(RichText::new(pct).size(11.0).color(Color32::from_rgb(200, 220, 255)));
                                        let minus = ui.add(
                                            Button::new(RichText::new("-").size(12.0).color(Color32::WHITE))
                                                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 24))
                                                .rounding(Rounding::same(6.0))
                                                .min_size(vec2(22.0, 20.0)),
                                        );
                                        if minus.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                            zoom_delta = -0.1;
                                        }
                                    });
                                });
                            });

                        ui.add_space(1.0);
                        let hint = if selected_count > 0 {
                            format!("{selected_count} selected · Ctrl+C for TOON")
                        } else {
                            "Hover msgs to select · Shift+Click range".to_string()
                        };
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(hint).size(10.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, 165)));
                        });
                    });
                });

            let bridge_rect = panel_area.response.rect.union(dot_hit_rect);
            if pointer.is_some_and(|p| bridge_rect.contains(p)) {
                panel_hovered = true;
                self.hacker_dock.last_hovered = Some(Instant::now());
            }
        }

        // Tiny Liquid Glass pearl dot (always in bottom-right corner)
        egui::Area::new(egui::Id::new("dce_liquid_glass_dot"))
            .order(Order::Foreground)
            .fixed_pos(dot_hit_rect.min)
            .show(ctx, |ui| {
                let (hit_r, resp) = ui.allocate_exact_size(dot_hit_rect.size(), Sense::hover());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let visual = Rect::from_center_size(hit_r.center(), dot_size);
                let fill = if selected_count > 0 {
                    Color32::from_rgba_unmultiplied(92, 126, 255, 215)
                } else {
                    Color32::from_rgba_unmultiplied(24, 30, 48, 205)
                };
                let stroke_col = if self.hacker_dock.open || resp.hovered() {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 190)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 115)
                };
                ui.painter().rect(
                    visual,
                    Rounding::same(visual.height() * 0.5),
                    fill,
                    Stroke::new(1.0, stroke_col),
                );
                if selected_count > 0 {
                    let count_str = if selected_count > 99 { "99+".to_string() } else { selected_count.to_string() };
                    ui.painter().text(
                        visual.center(),
                        Align2::CENTER_CENTER,
                        count_str,
                        FontId::proportional(10.5),
                        Color32::WHITE,
                    );
                } else {
                    // Subtle top-left specular glint inside the pearl orb
                    ui.painter().circle_filled(
                        visual.center() - vec2(2.0, 2.0),
                        2.5,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 175),
                    );
                }
            });

        // Collapse after grace period once pointer leaves both dot & panel
        if self.hacker_dock.open && !on_dot && !panel_hovered && !input_focused {
            let elapsed = self
                .hacker_dock
                .last_hovered
                .map(|t| t.elapsed())
                .unwrap_or(HOVER_CLOSE_GRACE);
            if elapsed >= HOVER_CLOSE_GRACE {
                self.hacker_dock.open = false;
            } else {
                ctx.request_repaint_after(HOVER_CLOSE_GRACE - elapsed);
            }
        }

        // Apply actions
        if clear_req {
            self.picked_msgs.1.clear();
            self.last_picked_msg = None;
            self.toast("Selection cleared", false);
        }
        if let (Some(fmt), Some(channel)) = (copy_req, ch) {
            self.copy_channel_export(channel, fmt);
        }
        if forward_req {
            if let Some(channel) = ch {
                if self.picked_msgs.0 == channel && !self.picked_msgs.1.is_empty() {
                    let ids: Vec<Id> = self.picked_msgs.1.iter().copied().collect();
                    self.start_multi_forward(channel, ids);
                    self.hacker_dock.open = false;
                }
            }
        }
        if let Some(word) = word_changed {
            self.rencord.set_setting_by_id(WORD_REACT_ID, "word", SettingValue::Text(word));
        }
        if let Some(v) = toggle_muted {
            self.rencord.set_enabled_by_id(HIDE_MUTED_ID, v);
            self.toast(if v { "Muted channels hidden" } else { "Muted channels shown" }, false);
        }
        if let Some(v) = toggle_members {
            self.rencord.set_enabled_by_id(HIDE_MEMBERS_ID, v);
            self.toast(if v { "Members & activity hidden" } else { "Members & activity shown" }, false);
        }
        if let Some(v) = toggle_rtl {
            self.rencord.set_enabled_by_id(ARABIC_RTL_ID, v);
            self.toast(if v { "Arabic RTL enabled" } else { "Arabic RTL disabled" }, false);
        }
        if zoom_delta.abs() > 0.01 {
            let next = crate::ui::shortcuts::zoom_step(self.prefs.zoom, zoom_delta);
            self.prefs.zoom = next;
            crate::features::apply_zoom(ctx, next);
            crate::features::save_prefs(self.config_dir.as_deref(), &self.prefs);
        }
    }
}
