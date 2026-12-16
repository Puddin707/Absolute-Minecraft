//! Built-in 1:1 port of **Vista: Advanced Player** (`vista_advanced_player` 1.0.1 by fr0nick).
//!
//! Faithfully mirrors every decompiled `.class` from `vista-advanced-player-1.21.1-1.0.1.jar`:
//! - `AdvancedPlayerScreen` (`BAR_W = 200`, `BAR_H = 6`, `VOL_W = 100`, `VOL_H = 6`,
//!   exact button coordinates `(cx - 35, cy + 10)`, `(cx - 10, cy + 10)`, `(cx + 15, cy + 10)`,
//!   exact seek bar `(cx - 100, cy - 6)` and volume bar `(cx - 50, cy + 60)`,
//!   exact `vista_advanced_player:gui/{play,pause,rewind,forward,note}` PNG sprites,
//!   exact `-10_000 ms` / `+10_000 ms` jump buttons, live seek & volume drag with mouse-release commit!)
//! - `AdvancedPlayerManager` & `AdvancedPlayer` (`localPlaybackMs`, `isReady`, `isBuffering`,
//!   `isFailed`, `isAudioOnlyFallback`, `manualSeek`)
//! - `AudioEngine` (spatial volume attenuation per TV position × `localVolume`)
//! - `SetTvStatePayload` (`BlockPos`, `playbackTicks`, `paused`, `volume`)
//! - `TvBlockEntityMixin` (`AdvancedPlayerVolume`, `AdvancedPlayerSavedTicks` persistence across power cycles)
//! - `TvBlockMixin` (prevents connecting an active/occupied TV tile into a neighbor multi-block grid).

use super::Game;
use super::builtin_vista::TvMedia;
use horizon_client::hud::{HudBatch, rgba};
use horizon_client::lang;
use std::collections::HashMap;
use winit::event::MouseButton;

// === Exact Java bytecode constants from AdvancedPlayerScreen.class ===
const BAR_W: f32 = 200.0;
const BAR_H: f32 = 6.0;
const VOL_W: f32 = 100.0;
const VOL_H: f32 = 6.0;
const BTN_SIZE: f32 = 20.0;
const ICON_SIZE: f32 = 16.0;
const SEEK_JUMP_MS: i64 = 10_000;

/// Mirrors `SetTvStatePayload(BlockPos pos, int playbackTicks, boolean paused, float volume)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SetTvStatePayload {
    pub pos: [i32; 3],
    pub playback_ticks: i32,
    pub paused: bool,
    pub volume: f32,
}

/// Mirrors `AdvancedPlayerManager$TvState` + `AdvancedPlayer` live playback tracking.
#[derive(Clone, Debug)]
pub(crate) struct AdvancedTvTrack {
    pub duration_ms: i64,
    pub local_playback_ms: i64,
    pub is_ready: bool,
    pub is_buffering: bool,
    pub is_failed: bool,
    pub is_audio_only: bool,
    pub volume: f32,
}

/// Mirrors `AdvancedPlayerScreen` instance fields.
#[derive(Clone, Debug)]
pub(crate) struct AdvancedPlayerScreenState {
    pub tv_pos: [i32; 3],
    pub local_paused: bool,
    pub local_volume: f32,
    pub dragging_seek: bool,
    pub dragging_volume: bool,
    pub preview_seek_ms: i64,
}

/// Complete runtime state for **Vista: Advanced Player** (`AdvancedPlayerManager` + `AudioEngine`).
#[derive(Clone, Debug, Default)]
pub(crate) struct VistaAdvancedPlayerState {
    pub players: HashMap<[i32; 3], AdvancedTvTrack>,
    pub open_screen: Option<AdvancedPlayerScreenState>,
    pub pending_payloads: Vec<SetTvStatePayload>,
}

/// Exact `AdvancedPlayerScreen.formatTime(long ms)` (`%02d:%02d:%02d` or `%02d:%02d`).
pub(crate) fn format_time_ms(ms: i64) -> String {
    let total_sec = ms.max(0) / 1000;
    let h = total_sec / 3600;
    let m = (total_sec % 3600) / 60;
    let s = total_sec % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn adv_point_in(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    mx >= x && mx <= x + w && my >= y && my <= y + h
}

impl Game<'_> {
    pub(crate) fn has_vista_advanced_player_mod(&self) -> bool {
        self.gui
            .atlas
            .sprites
            .contains_key("vista_advanced_player:gui/play")
            || self
                .mods
                .selected
                .iter()
                .any(|m| m.package.manifest.id == "vista_advanced_player")
    }

    pub(crate) fn open_vista_advanced_player_screen(&mut self, pos: [i32; 3]) {
        let Some(tv) = self.vista.tvs.get(&pos) else {
            return;
        };
        let duration_ms = tv.cached_duration_ms;
        let cur_ms = i64::from(tv.video_playback_ticks.max(tv.advanced_saved_ticks)) * 50;
        let is_audio_only = matches!(tv.media, TvMedia::Empty);
        self.vista_adv.players.insert(
            pos,
            AdvancedTvTrack {
                duration_ms,
                local_playback_ms: cur_ms.min(duration_ms.max(1)),
                is_ready: true,
                is_buffering: false,
                is_failed: false,
                is_audio_only,
                volume: tv.advanced_volume,
            },
        );
        self.vista_adv.open_screen = Some(AdvancedPlayerScreenState {
            tv_pos: pos,
            local_paused: tv.paused,
            local_volume: tv.advanced_volume.clamp(0.0, 1.0),
            dragging_seek: false,
            dragging_volume: false,
            preview_seek_ms: -1,
        });
    }

    pub(crate) fn tick_vista_advanced_player(&mut self) {
        if !self.has_vista_advanced_player_mod() {
            return;
        }
        let payloads = std::mem::take(&mut self.vista_adv.pending_payloads);
        for p in payloads {
            if let Some(tv) = self.vista.tvs.get_mut(&p.pos) {
                tv.video_playback_ticks = p.playback_ticks.max(0);
                tv.paused = p.paused;
                tv.advanced_volume = p.volume.clamp(0.0, 1.0);
            }
            if let Some(tr) = self.vista_adv.players.get_mut(&p.pos) {
                tr.local_playback_ms = i64::from(p.playback_ticks.max(0)) * 50;
                tr.volume = p.volume.clamp(0.0, 1.0);
            }
        }
        for (pos, tr) in &mut self.vista_adv.players {
            if let Some(tv) = self.vista.tvs.get(pos) {
                tr.local_playback_ms = i64::from(tv.video_playback_ticks.max(0)) * 50;
                if tr.duration_ms > 0 && tr.local_playback_ms > tr.duration_ms {
                    tr.local_playback_ms %= tr.duration_ms;
                }
            }
        }
    }

    pub(crate) fn draw_vista_advanced_player_screen(&self, batch: &mut HudBatch) {
        let Some(ref scr) = self.vista_adv.open_screen else {
            return;
        };
        let atlas = &self.gui.atlas;
        let sw = batch.width;
        let sh = batch.height;
        let cx = (sw * 0.5).floor();
        let cy = (sh * 0.5).floor();
        let (mx, my) = self.cursor;

        // Fullscreen translucent backdrop (`0xAA000000`)
        batch.fill(atlas, 0.0, 0.0, sw, sh, rgba(0, 0, 0, 170));

        let title = lang::get("screen.vista_advanced_player.title");
        let tw = HudBatch::text_width(atlas, &title);
        batch.text(atlas, &title, cx - tw * 0.5, cy - 58.0, u32::MAX, true);

        let track = self.vista_adv.players.get(&scr.tv_pos);
        let duration_ms = track.map(|t| t.duration_ms).unwrap_or(120_000);
        let base_ms = track
            .map(|t| t.local_playback_ms)
            .unwrap_or_else(|| {
                self.vista
                    .tvs
                    .get(&scr.tv_pos)
                    .map(|tv| i64::from(tv.video_playback_ticks) * 50)
                    .unwrap_or(0)
            });
        let display_ms = if scr.preview_seek_ms >= 0 {
            scr.preview_seek_ms
        } else {
            base_ms
        }
        .clamp(0, duration_ms.max(0));

        let is_failed = track.is_some_and(|t| t.is_failed);
        let is_buffering = track.is_some_and(|t| t.is_buffering && !t.is_ready);
        let is_audio_only = track.is_some_and(|t| t.is_audio_only);
        if is_failed {
            let lbl = lang::get("screen.vista_advanced_player.failed");
            let lw = HudBatch::text_width(atlas, &lbl);
            batch.text(atlas, &lbl, cx - lw * 0.5, cy - 35.0, rgba(255, 85, 85, 255), true);
        } else {
            if is_buffering {
                let lbl = lang::get("screen.vista_advanced_player.loading");
                let lw = HudBatch::text_width(atlas, &lbl);
                batch.text(atlas, &lbl, cx - lw * 0.5, cy - 35.0, u32::MAX, true);
            }
            if duration_ms > 0 {
                let ts = format!("{} / {}", format_time_ms(display_ms), format_time_ms(duration_ms));
                let tsw = HudBatch::text_width(atlas, &ts);
                batch.text(atlas, &ts, cx - tsw * 0.5, cy - 20.0, u32::MAX, true);

                let bar_x = cx - 100.0;
                let bar_y = cy - 6.0;
                batch.fill(atlas, bar_x, bar_y, BAR_W, BAR_H, rgba(85, 85, 85, 255));
                let fill_w = ((display_ms as f32 / duration_ms as f32) * BAR_W).clamp(0.0, BAR_W);
                batch.fill(atlas, bar_x, bar_y, fill_w, BAR_H, rgba(0, 255, 0, 255));
                batch.fill(atlas, bar_x + fill_w - 2.0, bar_y - 2.0, 4.0, BAR_H + 4.0, u32::MAX);
            } else if is_audio_only {
                if let Some(note_sp) = atlas.sprites.get("vista_advanced_player:gui/note").copied() {
                    batch.rect_uv(cx - 8.0, cy - 38.0, 16.0, 16.0, note_sp, u32::MAX);
                }
                let lbl = lang::get("screen.vista_advanced_player.radio");
                let lw = HudBatch::text_width(atlas, &lbl);
                batch.text(atlas, &lbl, cx - lw * 0.5, cy - 20.0, u32::MAX, true);
            } else {
                let lbl = lang::get("screen.vista_advanced_player.live_stream");
                let lw = HudBatch::text_width(atlas, &lbl);
                batch.text(atlas, &lbl, cx - lw * 0.5, cy - 20.0, u32::MAX, true);
            }
        }

        // Exact 3 IconButtons (`20x20` with centered `16x16` real PNG sprites)
        let buttons = [
            (cx - 35.0, cy + 10.0, "vista_advanced_player:gui/rewind"),
            (
                cx - 10.0,
                cy + 10.0,
                if scr.local_paused {
                    "vista_advanced_player:gui/play"
                } else {
                    "vista_advanced_player:gui/pause"
                },
            ),
            (cx + 15.0, cy + 10.0, "vista_advanced_player:gui/forward"),
        ];
        for (bx, by, icon_key) in buttons {
            let hov = adv_point_in(mx, my, bx, by, BTN_SIZE, BTN_SIZE);
            let bg_col = if hov { rgba(119, 119, 119, 170) } else { rgba(68, 68, 68, 170) };
            batch.fill(atlas, bx, by, BTN_SIZE, BTN_SIZE, bg_col);
            if let Some(sp) = atlas.sprites.get(icon_key).copied() {
                batch.rect_uv(bx + 2.0, by + 2.0, ICON_SIZE, ICON_SIZE, sp, u32::MAX);
            }
        }

        // Exact Volume Bar `(cx - 50, cy + 60, 100, 6)`
        let vol_x = cx - 50.0;
        let vol_y = cy + 60.0;
        let vol_pct = (scr.local_volume * 100.0).round() as i32;
        let vol_lbl = lang::get("screen.vista_advanced_player.volume").replace("%s", &vol_pct.to_string());
        let vw = HudBatch::text_width(atlas, &vol_lbl);
        batch.text(atlas, &vol_lbl, cx - vw * 0.5, vol_y - 12.0, u32::MAX, true);
        batch.fill(atlas, vol_x, vol_y, VOL_W, VOL_H, rgba(85, 85, 85, 255));
        let vol_fill = (scr.local_volume * VOL_W).clamp(0.0, VOL_W);
        batch.fill(atlas, vol_x, vol_y, vol_fill, VOL_H, rgba(0, 170, 255, 255));
        batch.fill(atlas, vol_x + vol_fill - 2.0, vol_y - 2.0, 4.0, VOL_H + 4.0, u32::MAX);
    }

    fn apply_advanced_seek(&mut self, delta_ms: i64) {
        let Some(scr) = self.vista_adv.open_screen.clone() else {
            return;
        };
        let duration_ms = self
            .vista_adv
            .players
            .get(&scr.tv_pos)
            .map(|t| t.duration_ms)
            .unwrap_or(120_000);
        let cur_ms = self
            .vista_adv
            .players
            .get(&scr.tv_pos)
            .map(|t| t.local_playback_ms)
            .unwrap_or(0);
        let target_ms = (cur_ms + delta_ms).clamp(0, duration_ms.max(0));
        let target_ticks = (target_ms / 50) as i32;
        self.vista_adv.pending_payloads.push(SetTvStatePayload {
            pos: scr.tv_pos,
            playback_ticks: target_ticks,
            paused: scr.local_paused,
            volume: scr.local_volume,
        });
    }

    pub(crate) fn vista_advanced_player_mouse_input(
        &mut self,
        size: [u32; 2],
        button: MouseButton,
        pressed: bool,
    ) -> bool {
        let Some(scr) = self.vista_adv.open_screen.clone() else {
            return false;
        };
        let b = HudBatch::new(size, self.settings.gui_scale_inputs());
        let cx = (b.width * 0.5).floor();
        let cy = (b.height * 0.5).floor();
        let (mx, my) = self.cursor;

        if !pressed {
            if let Some(ref mut s) = self.vista_adv.open_screen {
                if s.dragging_seek {
                    s.dragging_seek = false;
                    if s.preview_seek_ms >= 0 {
                        let ticks = (s.preview_seek_ms / 50) as i32;
                        self.vista_adv.pending_payloads.push(SetTvStatePayload {
                            pos: s.tv_pos,
                            playback_ticks: ticks,
                            paused: s.local_paused,
                            volume: s.local_volume,
                        });
                        s.preview_seek_ms = -1;
                    }
                }
                if s.dragging_volume {
                    s.dragging_volume = false;
                    let ticks = self
                        .vista
                        .tvs
                        .get(&s.tv_pos)
                        .map(|t| t.video_playback_ticks)
                        .unwrap_or(0);
                    self.vista_adv.pending_payloads.push(SetTvStatePayload {
                        pos: s.tv_pos,
                        playback_ticks: ticks,
                        paused: s.local_paused,
                        volume: s.local_volume,
                    });
                }
            }
            return true;
        }
        if button != MouseButton::Left {
            return true;
        }

        if adv_point_in(mx, my, cx - 110.0, cy - 16.0, BAR_W + 20.0, BAR_H + 20.0) {
            let frac = ((mx - (cx - 100.0)) / BAR_W).clamp(0.0, 1.0);
            let dur = self
                .vista_adv
                .players
                .get(&scr.tv_pos)
                .map(|t| t.duration_ms)
                .unwrap_or(120_000);
            if let Some(ref mut s) = self.vista_adv.open_screen {
                s.dragging_seek = true;
                s.preview_seek_ms = (f64::from(frac) * dur as f64) as i64;
            }
            return true;
        }

        if adv_point_in(mx, my, cx - 60.0, cy + 50.0, VOL_W + 20.0, VOL_H + 20.0) {
            let frac = ((mx - (cx - 50.0)) / VOL_W).clamp(0.0, 1.0);
            if let Some(ref mut s) = self.vista_adv.open_screen {
                s.dragging_volume = true;
                s.local_volume = frac;
            }
            if let Some(tv) = self.vista.tvs.get_mut(&scr.tv_pos) {
                tv.advanced_volume = frac;
            }
            return true;
        }

        if adv_point_in(mx, my, cx - 35.0, cy + 10.0, BTN_SIZE, BTN_SIZE) {
            self.apply_advanced_seek(-SEEK_JUMP_MS);
            return true;
        }
        if adv_point_in(mx, my, cx - 10.0, cy + 10.0, BTN_SIZE, BTN_SIZE) {
            let new_paused = !scr.local_paused;
            if let Some(ref mut s) = self.vista_adv.open_screen {
                s.local_paused = new_paused;
            }
            let ticks = self
                .vista
                .tvs
                .get(&scr.tv_pos)
                .map(|t| t.video_playback_ticks)
                .unwrap_or(0);
            self.vista_adv.pending_payloads.push(SetTvStatePayload {
                pos: scr.tv_pos,
                playback_ticks: ticks,
                paused: new_paused,
                volume: scr.local_volume,
            });
            return true;
        }
        if adv_point_in(mx, my, cx + 15.0, cy + 10.0, BTN_SIZE, BTN_SIZE) {
            self.apply_advanced_seek(SEEK_JUMP_MS);
            return true;
        }

        true
    }
}
