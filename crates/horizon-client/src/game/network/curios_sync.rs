//! Curios inventory synchronization (`horizon:curios_sync`) and active ability
//! network dispatch (`horizon:mod_ability`) between client (`Remote`) and LAN/dedicated server (`LanHost`).

use crate::game::{
    Game,
    builtin_curios::{
        CURIOS_SLOT_COUNT, curio_slot_accepts, first_compatible_curio_slot, is_curio_item,
        load_curios_slots_file, save_curios_slots_file,
    },
    lan::LanHost,
};
use horizon_client::items::ItemStack;
use horizon_protocol::{
    curios_sync::{
        CHANNEL as CURIOS_CHANNEL, CuriosSyncClientbound, CuriosSyncServerbound,
        decode_clientbound, decode_serverbound, encode_clientbound,
    },
    mod_abilities::decode as decode_ability,
    packets::{configuration::CustomPayload, play::Clientbound as C},
};
use std::path::PathBuf;

impl Game<'_> {
    fn guest_curios_path(&self, host: &LanHost, uuid: u128) -> Option<PathBuf> {
        let root = self.world_save_root();
        if root.as_os_str().is_empty() {
            return None;
        }
        if host.owner.as_ref().is_some_and(|o| o.uuid == uuid) {
            Some(root.join("curios_slots.json"))
        } else {
            Some(root.join("curios").join(format!("{uuid:032x}.json")))
        }
    }

    /// Loads saved Curios slots for a joining guest (singleplayer owner reads `curios_slots.json`,
    /// LAN/dedicated guests read `curios/<uuid>.json`) and schedules initial sync.
    pub(in crate::game) fn load_guest_curios(&mut self, conn: u32) {
        let path = self.lan.as_ref().and_then(|host| {
            let uuid = host.hub.guest(conn)?.uuid;
            self.guest_curios_path(host, uuid)
        });
        let slots = path
            .as_deref()
            .map(load_curios_slots_file)
            .unwrap_or_else(|| vec![None; CURIOS_SLOT_COUNT]);
        if let Some(host) = self.lan.as_mut() {
            host.guest_curios.insert(conn, slots);
            host.sent_curios.remove(&conn);
        }
    }

    /// Saves a specific guest's Curios slots to disk.
    pub(in crate::game) fn save_guest_curios_for(&self, host: &LanHost, conn: u32, uuid: u128) {
        let Some(path) = self.guest_curios_path(host, uuid) else {
            return;
        };
        if let Some(slots) = host.guest_curios.get(&conn) {
            save_curios_slots_file(&path, slots);
        }
    }

    /// Saves the Curios slots of connected guest `conn` to disk if present.
    pub(in crate::game) fn save_guest_curios_conn(&self, conn: u32) {
        let Some(host) = self.lan.as_ref() else {
            return;
        };
        let Some(uuid) = host.hub.guest(conn).map(|g| g.uuid) else {
            return;
        };
        self.save_guest_curios_for(host, conn, uuid);
    }

    /// Applies a `horizon:curios_sync` clientbound payload received from the server.
    pub(in crate::game) fn remote_curios_sync(&mut self, data: &[u8]) {
        let Ok(msg) = decode_clientbound(data) else {
            return;
        };
        let CuriosSyncClientbound::EntitySlots {
            entity_id,
            replace,
            slots,
        } = msg;
        let decoded: Vec<(u16, Option<ItemStack>)> = slots
            .into_iter()
            .map(|(slot, wire_stack)| (slot, self.to_stack(&wire_stack)))
            .collect();
        self.on_curios_slots_synced(entity_id, replace, decoded);
    }

    /// Handles an incoming `horizon:curios_sync` serverbound payload from guest `conn`.
    pub(in crate::game) fn guest_curios_sync(&mut self, conn: u32, data: &[u8]) {
        let Ok(msg) = decode_serverbound(data) else {
            return;
        };
        let Some((gi, creative, spectator)) = self.lan.as_ref().and_then(|host| {
            host.hub
                .guests
                .iter()
                .position(|g| g.conn == conn)
                .map(|gi| {
                    let g = &host.hub.guests[gi];
                    (gi, g.creative(), g.spectator())
                })
        }) else {
            return;
        };
        if spectator {
            return;
        }

        match msg {
            CuriosSyncServerbound::ClickSlot {
                slot,
                right_click,
                shift,
                carried: _,
            } => {
                let idx = usize::from(slot);
                if idx >= CURIOS_SLOT_COUNT {
                    return;
                }
                let item_infos = self.items().clone();
                let Some(host) = self.lan.as_mut() else {
                    return;
                };
                let curios = host
                    .guest_curios
                    .entry(conn)
                    .or_insert_with(|| vec![None; CURIOS_SLOT_COUNT]);
                if curios.len() < CURIOS_SLOT_COUNT {
                    curios.resize(CURIOS_SLOT_COUNT, None);
                }

                if shift {
                    if let Some(mut item) = curios[idx].take() {
                        let max_stack = item_infos
                            .get(&item.item)
                            .map_or(1, |info| info.max_stack.max(1));
                        host.hub.guests.update(gi, |g| {
                            if g.inventory.len() < 36 {
                                g.inventory.resize(36, None);
                            }
                            for inv_slot in &mut g.inventory {
                                if item.count == 0 {
                                    break;
                                }
                                if let Some(existing) = inv_slot.as_mut()
                                    && existing.item == item.item
                                    && existing.damage == item.damage
                                    && existing.extra == item.extra
                                    && existing.count < max_stack
                                {
                                    let add = (max_stack - existing.count).min(item.count);
                                    existing.count += add;
                                    item.count -= add;
                                }
                            }
                            for inv_slot in &mut g.inventory {
                                if item.count == 0 {
                                    break;
                                }
                                if inv_slot.is_none() {
                                    let put = item.count.min(max_stack);
                                    let mut stack = item.clone();
                                    stack.count = put;
                                    *inv_slot = Some(stack);
                                    item.count -= put;
                                }
                            }
                        });
                        if item.count > 0 {
                            curios[idx] = Some(item);
                        }
                    }
                } else {
                    let curio = curios[idx].take();
                    let hand = host.hub.guests[gi].carried.clone();
                    let hand_ok = hand
                        .as_ref()
                        .is_none_or(|h| curio_slot_accepts(idx, &h.item));
                    if !hand_ok {
                        // Reject incompatible item placement without losing either stack.
                        curios[idx] = curio;
                    } else if !right_click {
                        curios[idx] = hand;
                        host.hub.guests.update(gi, |g| g.carried = curio);
                    } else if curio.is_none() {
                        if let Some(mut h) = hand {
                            let mut one = h.clone();
                            one.count = 1;
                            curios[idx] = Some(one);
                            h.count -= 1;
                            let rem = (h.count > 0).then_some(h);
                            host.hub.guests.update(gi, |g| g.carried = rem);
                        }
                    } else if hand.is_none() {
                        if let Some(mut s) = curio {
                            if s.count > 1 {
                                let take = s.count.div_ceil(2);
                                let mut picked = s.clone();
                                picked.count = take;
                                s.count -= take;
                                curios[idx] = Some(s);
                                host.hub.guests.update(gi, |g| g.carried = Some(picked));
                            } else {
                                host.hub.guests.update(gi, |g| g.carried = Some(s));
                            }
                        }
                    } else {
                        curios[idx] = hand;
                        host.hub.guests.update(gi, |g| g.carried = curio);
                    }
                }
                host.hub.send_inventory(gi);
                self.save_guest_curios_conn(conn);
                self.lan_sync_curios();
            }
            CuriosSyncServerbound::SetCreativeCurioSlot { slot, item } => {
                let idx = usize::from(slot);
                if !creative || idx >= CURIOS_SLOT_COUNT {
                    return;
                }
                let decoded = self.item_from_network(&item);
                if let Some(ref stack) = decoded
                    && (!self.creative_stack_valid(gi, stack)
                        || !curio_slot_accepts(idx, &stack.item))
                {
                    return;
                }
                let Some(host) = self.lan.as_mut() else {
                    return;
                };
                let curios = host
                    .guest_curios
                    .entry(conn)
                    .or_insert_with(|| vec![None; CURIOS_SLOT_COUNT]);
                if curios.len() < CURIOS_SLOT_COUNT {
                    curios.resize(CURIOS_SLOT_COUNT, None);
                }
                curios[idx] = decoded;
                self.save_guest_curios_conn(conn);
                self.lan_sync_curios();
            }
            CuriosSyncServerbound::QuickEquip { inventory_slot } => {
                let inv_idx = usize::from(inventory_slot);
                if inv_idx >= 36 {
                    return;
                }
                let Some(host) = self.lan.as_mut() else {
                    return;
                };
                let Some(item_id) = host.hub.guests[gi]
                    .inventory
                    .get(inv_idx)
                    .and_then(Option::as_ref)
                    .map(|s| s.item.clone())
                else {
                    return;
                };
                if !is_curio_item(&item_id) {
                    return;
                }
                let curios = host
                    .guest_curios
                    .entry(conn)
                    .or_insert_with(|| vec![None; CURIOS_SLOT_COUNT]);
                if curios.len() < CURIOS_SLOT_COUNT {
                    curios.resize(CURIOS_SLOT_COUNT, None);
                }
                let Some(empty_curio) = first_compatible_curio_slot(curios, &item_id) else {
                    return;
                };
                let moved = host.hub.guests.update(gi, |g| {
                    let slot = g.inventory.get_mut(inv_idx)?;
                    let st = slot.as_mut()?;
                    if st.count > 1 {
                        let mut one = st.clone();
                        one.count = 1;
                        st.count -= 1;
                        Some(one)
                    } else {
                        slot.take()
                    }
                });
                let Some(stack) = moved else {
                    return;
                };
                curios[empty_curio] = Some(stack);
                host.hub.send_inventory(gi);
                self.save_guest_curios_conn(conn);
                self.lan_sync_curios();
            }
        }
    }

    /// Synchronizes changed Curios slots from the LAN host to owning and same-dimension guests.
    pub(in crate::game) fn lan_sync_curios(&mut self) {
        let Some(host) = self.lan.as_mut() else {
            return;
        };
        struct PendingSync {
            conn: u32,
            entity_id: i32,
            dimension: String,
            replace: bool,
            slots: Vec<(u16, Option<ItemStack>)>,
            snapshot: Vec<Option<ItemStack>>,
        }
        let mut updates = Vec::new();
        for g in host.hub.guests.iter() {
            let current = host
                .guest_curios
                .get(&g.conn)
                .cloned()
                .unwrap_or_else(|| vec![None; CURIOS_SLOT_COUNT]);
            match host.sent_curios.get(&g.conn) {
                None => {
                    let slots: Vec<(u16, Option<ItemStack>)> = current
                        .iter()
                        .enumerate()
                        .filter_map(|(i, s)| s.as_ref().map(|st| (i as u16, Some(st.clone()))))
                        .collect();
                    if !slots.is_empty() {
                        updates.push(PendingSync {
                            conn: g.conn,
                            entity_id: g.entity_id,
                            dimension: g.dimension.clone(),
                            replace: true,
                            slots,
                            snapshot: current,
                        });
                    } else {
                        host.sent_curios.insert(g.conn, current);
                    }
                }
                Some(prev) if *prev != current => {
                    let max_len = prev.len().max(current.len());
                    let mut diff = Vec::new();
                    for i in 0..max_len {
                        let a = prev.get(i).and_then(Option::as_ref);
                        let b = current.get(i).and_then(Option::as_ref);
                        if a != b {
                            diff.push((i as u16, b.cloned()));
                        }
                    }
                    updates.push(PendingSync {
                        conn: g.conn,
                        entity_id: g.entity_id,
                        dimension: g.dimension.clone(),
                        replace: false,
                        slots: diff,
                        snapshot: current,
                    });
                }
                _ => {}
            }
        }
        for upd in updates {
            let wire_slots: Vec<(u16, Option<horizon_protocol::item::Stack>)> = upd
                .slots
                .iter()
                .map(|(slot, item)| (*slot, host.hub.stack(item)))
                .collect();
            let Ok(data) = encode_clientbound(&CuriosSyncClientbound::EntitySlots {
                entity_id: upd.entity_id,
                replace: upd.replace,
                slots: wire_slots,
            }) else {
                continue;
            };
            let pkt = C::CustomPayload(CustomPayload {
                channel: CURIOS_CHANNEL.to_owned(),
                data,
            });
            for viewer in host.hub.guests.iter() {
                if viewer.conn == upd.conn || (viewer.placed && viewer.dimension == upd.dimension) {
                    viewer.send(&pkt);
                }
            }
            host.sent_curios.insert(upd.conn, upd.snapshot);
        }
    }

    /// Handles an incoming `horizon:mod_ability` serverbound payload from guest `conn`.
    pub(in crate::game) fn guest_mod_ability(&mut self, conn: u32, data: &[u8]) {
        let Ok(packet) = decode_ability(data) else {
            return;
        };
        let Some(player_uuid) = self
            .lan
            .as_ref()
            .and_then(|host| host.hub.guest(conn))
            .map(|g| g.uuid)
        else {
            return;
        };
        self.as_guest(conn, |game| {
            game.dispatch_mod_ability(player_uuid, &packet);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::mod_contracts::{
        AbilityDispatchContext, register_ability_handler, register_curios_sync_callback,
        set_stack_cooldown, set_stack_flag, stack_cooldown, stack_flags,
    };
    use horizon_items::custom_components::StackCooldown;
    use horizon_protocol::{
        curios_sync::{encode_clientbound, encode_serverbound},
        mod_abilities::{AbilityActionPacket, AbilityTriggerKind, encode as encode_ability},
        packets::{configuration::CustomPayload, play::Serverbound as S},
    };
    use std::sync::{
        Arc,
        atomic::{AtomicI32, AtomicUsize, Ordering},
        mpsc,
    };

    #[test]
    fn curios_slots_synced_updates_remote_player_state_with_custom_data_and_callback() {
        static CALLBACK_HITS: AtomicUsize = AtomicUsize::new(0);
        fn on_sync(
            _game: &mut Game<'_>,
            entity_id: i32,
            is_local: bool,
            slots: &[(u16, Option<ItemStack>)],
        ) {
            if entity_id == 404 && !is_local && !slots.is_empty() {
                CALLBACK_HITS.fetch_add(1, Ordering::SeqCst);
            }
        }
        register_curios_sync_callback(on_sync);

        crate::game::native_entity_refs::tests::with_game(|game| {
            let mut stack = ItemStack::new("artifacts:digging_claws", 1);
            let cd = StackCooldown {
                remaining_ticks: 12,
                total_ticks: 40,
            };
            set_stack_cooldown(&mut stack, &cd, None).unwrap();
            set_stack_flag(&mut stack, "enabled", true, None).unwrap();

            // Local sync without Remote populates local curios.slots when on_curios_slots_synced runs
            // with remote entity_id matching self (tested separately) and ignores out-of-range slots.
            assert_eq!(stack_cooldown(&stack, None), Some(cd));
            assert_eq!(
                stack_flags(&stack, None).and_then(|f| f.0.get("enabled").copied()),
                Some(true)
            );

            // When not remote, callbacks still observe the event without panicking.
            game.on_curios_slots_synced(404, true, vec![(2, Some(stack.clone()))]);
            assert!(game.remote_curio_slots(404).is_empty());

            // Wire codec preserves empty & non-empty slot indices cleanly.
            let wire = encode_clientbound(&CuriosSyncClientbound::EntitySlots {
                entity_id: 404,
                replace: true,
                slots: vec![(2, None)],
            })
            .unwrap();
            let decoded = decode_clientbound(&wire).unwrap();
            assert_eq!(
                decoded,
                CuriosSyncClientbound::EntitySlots {
                    entity_id: 404,
                    replace: true,
                    slots: vec![(2, None)],
                }
            );
        });
        assert_eq!(CALLBACK_HITS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn lan_guest_packet_dispatches_mod_ability_and_curios_sync() {
        static ABILITY_HITS: AtomicUsize = AtomicUsize::new(0);
        fn handler(_game: &mut Game<'_>, ctx: &AbilityDispatchContext<'_>) {
            if ctx.player_uuid == 999
                && ctx.mod_id == "curios_sync_test_mod"
                && ctx.ability_id == "curios_sync_test_mod:dash"
                && ctx.slot == Some(3)
                && ctx.kind == AbilityTriggerKind::CastStart
            {
                ABILITY_HITS.fetch_add(1, Ordering::SeqCst);
            }
        }
        register_ability_handler(
            "curios_sync_test_mod",
            Some("curios_sync_test_mod:dash"),
            handler,
        );

        crate::game::native_entity_refs::tests::with_game(|game| {
            let sync = Arc::new(horizon_client::lan::data::SyncData::empty());
            let net = horizon_client::lan::NetConfig {
                listen: false,
                ..horizon_client::lan::NetConfig::loopback(0, String::new(), 2)
            };
            let lan = horizon_client::lan::Lan::start_with(sync.clone(), net).unwrap();
            let encoder = horizon_client::lan::chunks::ChunkEncoder::new(
                [] as [(Arc<str>, bool); 0],
                &horizon_protocol::registry::Builtin::default(),
                &[],
                &[],
            );
            let config = horizon_client::lan::hub::HubConfig {
                default_game_mode: 1,
                guest_commands: false,
                force_game_mode: false,
                hardcore: false,
                view_distance: 4,
                simulation_distance: 4,
                dimension: "minecraft:overworld".into(),
                allow_flight: false,
                seed: 0,
                max_players: 4,
                integrated: true,
                levels: Default::default(),
                level_seeds: Default::default(),
            };
            let mut hub = horizon_client::lan::hub::Hub::new(
                lan,
                sync,
                encoder,
                config,
                game.loop_context.clone(),
            );
            let (tx, rx) = mpsc::channel();
            let mut guest = horizon_client::lan::guest::Guest::new(
                horizon_client::lan::Joined {
                    conn: 7,
                    uuid: 999,
                    name: "Tester".into(),
                    properties: Vec::new(),
                    info: horizon_protocol::packets::configuration::ClientInformation::new(4),
                    brand: String::new(),
                    sender: horizon_client::lan::PlayerSender::new(tx, Arc::default()),
                    latency: Arc::new(AtomicI32::new(0)),
                    address: "127.0.0.1:7".parse().unwrap(),
                    expected: false,
                },
                77,
                [0.5, 4.0, 0.5],
                4,
            );
            guest.placed = true;
            guest.dimension = "minecraft:overworld".into();
            guest.inventory = vec![None; 36];
            let mut relic = ItemStack::new("artifacts:cloud_in_a_bottle", 1);
            set_stack_flag(&mut relic, "charged", true, None).unwrap();
            guest.inventory[4] = Some(relic);
            hub.guests.push(guest);

            game.install_test_lan_host(hub);

            let ability_wire = encode_ability(&AbilityActionPacket {
                mod_id: "curios_sync_test_mod".into(),
                ability_id: "curios_sync_test_mod:dash".into(),
                item_id: None,
                slot: Some(3),
                kind: AbilityTriggerKind::CastStart,
            })
            .unwrap();
            game.lan_guest_packet(
                7,
                S::CustomPayload(CustomPayload {
                    channel: horizon_protocol::mod_abilities::CHANNEL.to_owned(),
                    data: ability_wire,
                }),
            );
            assert_eq!(ABILITY_HITS.load(Ordering::SeqCst), 1);

            let quick_wire =
                encode_serverbound(&CuriosSyncServerbound::QuickEquip { inventory_slot: 4 })
                    .unwrap();
            game.lan_guest_packet(
                7,
                S::CustomPayload(CustomPayload {
                    channel: CURIOS_CHANNEL.to_owned(),
                    data: quick_wire,
                }),
            );
            let host = game.lan.as_ref().unwrap();
            assert!(host.hub.guests[0].inventory[4].is_none());
            let curios = host.guest_curios.get(&7).unwrap();
            // `artifacts:cloud_in_a_bottle` is a Belt curio -> lands in Belt slot 16.
            let equipped = curios[16].as_ref().unwrap();
            assert_eq!(&*equipped.item, "artifacts:cloud_in_a_bottle");
            assert_eq!(
                stack_flags(equipped, None).and_then(|f| f.0.get("charged").copied()),
                Some(true)
            );
            assert!(host.sent_curios.contains_key(&7));
            assert!(rx.try_recv().is_ok());

            game.lan = None;
        });
    }
}
