//! Edge-triggered and channeled ability keybind state tracker for mods.
use std::collections::BTreeMap;

/// How a mod ability keybind behaves when pressed/held/released.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityTriggerMode {
    /// Fires `CastStart` on press, optional `CastTick` while held, and `CastEnd` on release/screen open.
    Cast { emit_ticks: bool },
    /// Fires `Toggle` once on rising edge (ignores OS key repeat).
    Toggle,
}

/// Activation stage emitted by [`AbilityInputTracker::poll`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbilityActivationStage {
    CastStart,
    CastTick,
    CastEnd,
    Toggle,
}

/// Static keybind-to-ability mapping polled each tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbilityKeySpec {
    pub owner: &'static str,
    pub key_id: &'static str,
    pub ability_id: &'static str,
    pub mode: AbilityTriggerMode,
}

/// One ability activation edge emitted during [`AbilityInputTracker::poll`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbilityTriggerEvent {
    pub owner: &'static str,
    pub key_id: &'static str,
    pub ability_id: &'static str,
    pub stage: AbilityActivationStage,
}

/// Stateful per-tick edge detector for active mod ability keybinds.
#[derive(Clone, Debug, Default)]
pub struct AbilityInputTracker {
    held: BTreeMap<(&'static str, &'static str), &'static str>,
}

impl AbilityInputTracker {
    /// Polls all `specs` against current key state (`is_down`, `consume_click`).
    ///
    /// When `screen_open` is true, any currently held cast abilities emit `CastEnd`
    /// and are cleared cleanly.
    pub fn poll(
        &mut self,
        specs: &[AbilityKeySpec],
        screen_open: bool,
        mut is_down: impl FnMut(&str, &str) -> bool,
        mut consume_click: impl FnMut(&str, &str) -> bool,
    ) -> Vec<AbilityTriggerEvent> {
        let mut events = Vec::new();
        if screen_open {
            let held = std::mem::take(&mut self.held);
            for ((owner, key_id), ability_id) in held {
                events.push(AbilityTriggerEvent {
                    owner,
                    key_id,
                    ability_id,
                    stage: AbilityActivationStage::CastEnd,
                });
            }
            return events;
        }

        for spec in specs {
            let key = (spec.owner, spec.key_id);
            let down = is_down(spec.owner, spec.key_id);
            let mut clicked = false;
            while consume_click(spec.owner, spec.key_id) {
                clicked = true;
            }
            let was_down = self.held.contains_key(&key);

            match spec.mode {
                AbilityTriggerMode::Toggle => {
                    if !was_down && (down || clicked) {
                        events.push(AbilityTriggerEvent {
                            owner: spec.owner,
                            key_id: spec.key_id,
                            ability_id: spec.ability_id,
                            stage: AbilityActivationStage::Toggle,
                        });
                    }
                    if down {
                        self.held.insert(key, spec.ability_id);
                    } else {
                        self.held.remove(&key);
                    }
                }
                AbilityTriggerMode::Cast { emit_ticks } => {
                    if !was_down && down {
                        self.held.insert(key, spec.ability_id);
                        events.push(AbilityTriggerEvent {
                            owner: spec.owner,
                            key_id: spec.key_id,
                            ability_id: spec.ability_id,
                            stage: AbilityActivationStage::CastStart,
                        });
                    } else if !was_down && !down && clicked {
                        events.push(AbilityTriggerEvent {
                            owner: spec.owner,
                            key_id: spec.key_id,
                            ability_id: spec.ability_id,
                            stage: AbilityActivationStage::CastStart,
                        });
                        events.push(AbilityTriggerEvent {
                            owner: spec.owner,
                            key_id: spec.key_id,
                            ability_id: spec.ability_id,
                            stage: AbilityActivationStage::CastEnd,
                        });
                    } else if was_down && down {
                        if emit_ticks {
                            events.push(AbilityTriggerEvent {
                                owner: spec.owner,
                                key_id: spec.key_id,
                                ability_id: spec.ability_id,
                                stage: AbilityActivationStage::CastTick,
                            });
                        }
                    } else if was_down && !down {
                        self.held.remove(&key);
                        events.push(AbilityTriggerEvent {
                            owner: spec.owner,
                            key_id: spec.key_id,
                            ability_id: spec.ability_id,
                            stage: AbilityActivationStage::CastEnd,
                        });
                    }
                }
            }
        }
        events
    }

    /// Drops held state without emitting events (e.g. on disconnect/world leave).
    pub fn reset(&mut self) {
        self.held.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymapping::{KeyAction, MappingContext, ModBinding, ModKeys};

    fn make_keys(owner: &'static str, id: &'static str, input: &str) -> ModKeys {
        let mut keys = ModKeys::default();
        keys.bind([ModBinding {
            owner,
            id,
            input: input.to_owned(),
            modifiers: 0,
            context: MappingContext::InGame,
        }]);
        keys
    }

    fn poll_test(
        tracker: &mut AbilityInputTracker,
        specs: &[AbilityKeySpec],
        screen_open: bool,
        keys: &mut ModKeys,
    ) -> Vec<AbilityTriggerEvent> {
        let downs: Vec<bool> = specs
            .iter()
            .map(|s| keys.is_down(s.owner, s.key_id, 0, false))
            .collect();
        tracker.poll(
            specs,
            screen_open,
            |o, k| {
                specs
                    .iter()
                    .position(|s| s.owner == o && s.key_id == k)
                    .map_or(false, |idx| downs[idx])
            },
            |o, k| keys.consume_click(o, k),
        )
    }

    #[test]
    fn toggle_fires_once_on_press_and_ignores_repeats() {
        let mut keys = make_keys("artifacts", "toggle_warp", "key.keyboard.v");
        let mut tracker = AbilityInputTracker::default();
        let specs = [AbilityKeySpec {
            owner: "artifacts",
            key_id: "toggle_warp",
            ability_id: "artifacts:warp_drive",
            mode: AbilityTriggerMode::Toggle,
        }];

        keys.input("key.keyboard.v", KeyAction::Press, false, false, 0);
        let ev1 = poll_test(&mut tracker, &specs, false, &mut keys);
        assert_eq!(ev1.len(), 1);
        assert_eq!(ev1[0].stage, AbilityActivationStage::Toggle);

        // OS repeats while held must not re-trigger Toggle.
        keys.input("key.keyboard.v", KeyAction::Repeat, false, false, 0);
        let ev2 = poll_test(&mut tracker, &specs, false, &mut keys);
        assert!(ev2.is_empty());

        // Release and re-press triggers Toggle again.
        keys.input("key.keyboard.v", KeyAction::Release, false, false, 0);
        let ev3 = poll_test(&mut tracker, &specs, false, &mut keys);
        assert!(ev3.is_empty());

        keys.input("key.keyboard.v", KeyAction::Press, false, false, 0);
        let ev4 = poll_test(&mut tracker, &specs, false, &mut keys);
        assert_eq!(ev4.len(), 1);
        assert_eq!(ev4[0].stage, AbilityActivationStage::Toggle);
    }

    #[test]
    fn cast_emits_start_tick_and_end_across_hold_and_release() {
        let mut keys = make_keys("relics", "active_ability", "key.keyboard.v");
        let mut tracker = AbilityInputTracker::default();
        let specs = [AbilityKeySpec {
            owner: "relics",
            key_id: "active_ability",
            ability_id: "relics:active_ability",
            mode: AbilityTriggerMode::Cast { emit_ticks: true },
        }];

        keys.input("key.keyboard.v", KeyAction::Press, false, false, 0);
        let s1 = poll_test(&mut tracker, &specs, false, &mut keys);
        assert_eq!(
            s1.iter().map(|e| e.stage).collect::<Vec<_>>(),
            [AbilityActivationStage::CastStart]
        );

        let s2 = poll_test(&mut tracker, &specs, false, &mut keys);
        assert_eq!(
            s2.iter().map(|e| e.stage).collect::<Vec<_>>(),
            [AbilityActivationStage::CastTick]
        );

        keys.input("key.keyboard.v", KeyAction::Release, false, false, 0);
        let s3 = poll_test(&mut tracker, &specs, false, &mut keys);
        assert_eq!(
            s3.iter().map(|e| e.stage).collect::<Vec<_>>(),
            [AbilityActivationStage::CastEnd]
        );
    }

    #[test]
    fn fast_single_tick_tap_via_consume_click_emits_start_and_end() {
        let mut keys = make_keys("relics", "active_ability", "key.keyboard.v");
        let mut tracker = AbilityInputTracker::default();
        let specs = [AbilityKeySpec {
            owner: "relics",
            key_id: "active_ability",
            ability_id: "relics:active_ability",
            mode: AbilityTriggerMode::Cast { emit_ticks: true },
        }];

        keys.input("key.keyboard.v", KeyAction::Press, false, false, 0);
        keys.input("key.keyboard.v", KeyAction::Release, false, false, 0);
        let events = poll_test(&mut tracker, &specs, false, &mut keys);
        assert_eq!(
            events.iter().map(|e| e.stage).collect::<Vec<_>>(),
            [
                AbilityActivationStage::CastStart,
                AbilityActivationStage::CastEnd
            ]
        );
    }

    #[test]
    fn screen_opening_emits_cast_end_for_held_abilities() {
        let mut keys = make_keys("relics", "active_ability", "key.keyboard.v");
        let mut tracker = AbilityInputTracker::default();
        let specs = [AbilityKeySpec {
            owner: "relics",
            key_id: "active_ability",
            ability_id: "relics:active_ability",
            mode: AbilityTriggerMode::Cast { emit_ticks: true },
        }];

        keys.input("key.keyboard.v", KeyAction::Press, false, false, 0);
        let _ = poll_test(&mut tracker, &specs, false, &mut keys);

        let end_events = poll_test(&mut tracker, &specs, true, &mut keys);
        assert_eq!(
            end_events.iter().map(|e| e.stage).collect::<Vec<_>>(),
            [AbilityActivationStage::CastEnd]
        );
        assert!(poll_test(&mut tracker, &specs, true, &mut keys).is_empty());
    }
}
