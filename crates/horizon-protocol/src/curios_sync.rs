//! Play custom payload codec for Curios accessory slot synchronization.
use crate::{
    Error, Result,
    buf::{Codec, Reader, Writer},
    item::{DelimitedSlot, Hashed, HashedSlot, Slot, Stack},
};

/// Reserved engine custom payload channel for Curios sync (both directions in Play).
pub const CHANNEL: &str = "horizon:curios_sync";
/// Protocol version marker for Curios sync.
pub const VERSION: &str = "1";
/// Maximum Curios slot index / slot count in a single message.
pub const MAX_SLOTS: usize = 256;

/// Clientbound Curios synchronization payload.
#[derive(Clone, Debug, PartialEq)]
pub enum CuriosSyncClientbound {
    EntitySlots {
        entity_id: i32,
        replace: bool,
        slots: Vec<(u16, Option<Stack>)>,
    },
}

/// Serverbound Curios interaction payload.
#[derive(Clone, Debug, PartialEq)]
pub enum CuriosSyncServerbound {
    ClickSlot {
        slot: u16,
        right_click: bool,
        shift: bool,
        carried: Option<Hashed>,
    },
    SetCreativeCurioSlot {
        slot: u16,
        item: Option<Stack>,
    },
    QuickEquip {
        inventory_slot: u16,
    },
}

pub fn encode_clientbound(msg: &CuriosSyncClientbound) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    match msg {
        CuriosSyncClientbound::EntitySlots {
            entity_id,
            replace,
            slots,
        } => {
            if slots.len() > MAX_SLOTS {
                return Err(Error::new("curios_sync: too many slots"));
            }
            w.u8(0);
            w.varint(*entity_id);
            w.bool(*replace);
            w.varint(slots.len() as i32);
            for (slot, item) in slots {
                if usize::from(*slot) >= MAX_SLOTS {
                    return Err(Error::new("curios_sync: slot index out of range"));
                }
                w.u16(*slot);
                Slot::write(item, &mut w);
            }
        }
    }
    Ok(w.data)
}

pub fn decode_clientbound(data: &[u8]) -> Result<CuriosSyncClientbound> {
    let mut r = Reader::new(data);
    let tag = r.u8()?;
    let msg = match tag {
        0 => {
            let entity_id = r.varint()?;
            let replace = r.bool()?;
            let count = r.count(MAX_SLOTS)?;
            let mut slots = Vec::with_capacity(count);
            for _ in 0..count {
                let slot = r.u16()?;
                if usize::from(slot) >= MAX_SLOTS {
                    return Err(Error::new("curios_sync: slot index out of range"));
                }
                let item = Slot::read(&mut r)?;
                slots.push((slot, item));
            }
            CuriosSyncClientbound::EntitySlots {
                entity_id,
                replace,
                slots,
            }
        }
        other => return Err(Error::new(format!("curios_sync: unknown tag {other}"))),
    };
    if r.remaining() > 0 {
        return Err(Error::new("curios_sync: trailing bytes"));
    }
    Ok(msg)
}

pub fn encode_serverbound(msg: &CuriosSyncServerbound) -> Result<Vec<u8>> {
    let mut w = Writer::new();
    match msg {
        CuriosSyncServerbound::ClickSlot {
            slot,
            right_click,
            shift,
            carried,
        } => {
            if usize::from(*slot) >= MAX_SLOTS {
                return Err(Error::new("curios_sync: slot index out of range"));
            }
            w.u8(0);
            w.u16(*slot);
            w.bool(*right_click);
            w.bool(*shift);
            HashedSlot::write(carried, &mut w);
        }
        CuriosSyncServerbound::SetCreativeCurioSlot { slot, item } => {
            if usize::from(*slot) >= MAX_SLOTS {
                return Err(Error::new("curios_sync: slot index out of range"));
            }
            w.u8(1);
            w.u16(*slot);
            DelimitedSlot::write(item, &mut w);
        }
        CuriosSyncServerbound::QuickEquip { inventory_slot } => {
            if usize::from(*inventory_slot) >= MAX_SLOTS {
                return Err(Error::new("curios_sync: inventory slot index out of range"));
            }
            w.u8(2);
            w.u16(*inventory_slot);
        }
    }
    Ok(w.data)
}

pub fn decode_serverbound(data: &[u8]) -> Result<CuriosSyncServerbound> {
    let mut r = Reader::new(data);
    let tag = r.u8()?;
    let msg = match tag {
        0 => {
            let slot = r.u16()?;
            if usize::from(slot) >= MAX_SLOTS {
                return Err(Error::new("curios_sync: slot index out of range"));
            }
            let right_click = r.bool()?;
            let shift = r.bool()?;
            let carried = HashedSlot::read(&mut r)?;
            CuriosSyncServerbound::ClickSlot {
                slot,
                right_click,
                shift,
                carried,
            }
        }
        1 => {
            let slot = r.u16()?;
            if usize::from(slot) >= MAX_SLOTS {
                return Err(Error::new("curios_sync: slot index out of range"));
            }
            let item = DelimitedSlot::read(&mut r)?;
            CuriosSyncServerbound::SetCreativeCurioSlot { slot, item }
        }
        2 => {
            let inventory_slot = r.u16()?;
            if usize::from(inventory_slot) >= MAX_SLOTS {
                return Err(Error::new("curios_sync: inventory slot index out of range"));
            }
            CuriosSyncServerbound::QuickEquip { inventory_slot }
        }
        other => return Err(Error::new(format!("curios_sync: unknown tag {other}"))),
    };
    if r.remaining() > 0 {
        return Err(Error::new("curios_sync: trailing bytes"));
    }
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{Component, custom};
    use horizon_core::nbt::Tag;

    #[test]
    fn clientbound_entity_slots_roundtrips_including_custom_nbt_components() {
        custom::ensure_test_types();
        let custom_id = custom::id("relics:data").unwrap();
        let mut stack = Stack::new(1, 1);
        stack.added.push((
            custom_id,
            Component::Nbt(Tag::compound([("xp", Tag::Int(42))])),
        ));

        let full_slots: Vec<(u16, Option<Stack>)> = (0..30)
            .map(|i| (i, if i == 0 { Some(stack.clone()) } else { None }))
            .collect();

        for msg in [
            CuriosSyncClientbound::EntitySlots {
                entity_id: 7,
                replace: true,
                slots: vec![],
            },
            CuriosSyncClientbound::EntitySlots {
                entity_id: 42,
                replace: false,
                slots: vec![(3, Some(stack.clone()))],
            },
            CuriosSyncClientbound::EntitySlots {
                entity_id: 99,
                replace: true,
                slots: full_slots,
            },
        ] {
            let bytes = encode_clientbound(&msg).unwrap();
            let decoded = decode_clientbound(&bytes).unwrap();
            assert_eq!(decoded, msg);
        }
    }

    #[test]
    fn serverbound_messages_roundtrip_and_reject_malformed_inputs() {
        custom::ensure_test_types();
        let custom_id = custom::id("relics:data").unwrap();
        let mut stack = Stack::new(2, 1);
        stack.added.push((
            custom_id,
            Component::Nbt(Tag::compound([("xp", Tag::Int(5))])),
        ));

        let cases = [
            CuriosSyncServerbound::ClickSlot {
                slot: 4,
                right_click: true,
                shift: false,
                carried: Some(Hashed::of(&stack)),
            },
            CuriosSyncServerbound::SetCreativeCurioSlot {
                slot: 12,
                item: Some(stack),
            },
            CuriosSyncServerbound::QuickEquip { inventory_slot: 3 },
        ];
        for msg in cases {
            let bytes = encode_serverbound(&msg).unwrap();
            let decoded = decode_serverbound(&bytes).unwrap();
            assert_eq!(decoded, msg);
        }

        // Trailing bytes rejected.
        let mut bytes =
            encode_serverbound(&CuriosSyncServerbound::QuickEquip { inventory_slot: 1 }).unwrap();
        bytes.push(0xAA);
        assert!(decode_serverbound(&bytes).is_err());

        // Out-of-range slot rejected.
        assert!(
            encode_serverbound(&CuriosSyncServerbound::QuickEquip {
                inventory_slot: 256
            })
            .is_err()
        );
        assert!(
            encode_clientbound(&CuriosSyncClientbound::EntitySlots {
                entity_id: 1,
                replace: true,
                slots: vec![(0, None); 257],
            })
            .is_err()
        );
    }
}
