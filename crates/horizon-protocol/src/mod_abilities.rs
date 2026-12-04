//! Serverbound Play custom payload for active mod ability casts and toggles.
use crate::{
    Error, Result,
    buf::{Reader, Writer},
};

/// Reserved serverbound Play channel for mod active abilities.
pub const CHANNEL: &str = "horizon:mod_ability";
/// Maximum byte length of `mod_id`, `ability_id`, or `item_id` on the wire.
pub const MAX_ID_LEN: usize = 128;

/// Stage of a mod ability trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AbilityTriggerKind {
    CastStart = 0,
    CastTick = 1,
    CastEnd = 2,
    Toggle = 3,
}

impl AbilityTriggerKind {
    fn from_u8(v: u8) -> Result<Self> {
        match v {
            0 => Ok(Self::CastStart),
            1 => Ok(Self::CastTick),
            2 => Ok(Self::CastEnd),
            3 => Ok(Self::Toggle),
            other => Err(Error::new(format!("mod_ability: unknown kind {other}"))),
        }
    }
}

/// Client-to-server mod ability cast or toggle action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbilityActionPacket {
    pub mod_id: String,
    pub ability_id: String,
    pub item_id: Option<String>,
    pub slot: Option<u16>,
    pub kind: AbilityTriggerKind,
}

fn validate_id(name: &str, field: &str) -> Result<()> {
    if name.is_empty() || name.len() > MAX_ID_LEN {
        return Err(Error::new(format!("mod_ability: invalid {field} length")));
    }
    Ok(())
}

pub fn encode(packet: &AbilityActionPacket) -> Result<Vec<u8>> {
    validate_id(&packet.mod_id, "mod_id")?;
    validate_id(&packet.ability_id, "ability_id")?;
    if let Some(item_id) = &packet.item_id {
        validate_id(item_id, "item_id")?;
    }
    let mut w = Writer::new();
    w.string(&packet.mod_id);
    w.string(&packet.ability_id);
    w.u8(packet.kind as u8);
    let flags = u8::from(packet.item_id.is_some()) | (u8::from(packet.slot.is_some()) << 1);
    w.u8(flags);
    if let Some(item_id) = &packet.item_id {
        w.string(item_id);
    }
    if let Some(slot) = packet.slot {
        w.u16(slot);
    }
    Ok(w.data)
}

pub fn decode(data: &[u8]) -> Result<AbilityActionPacket> {
    let mut r = Reader::new(data);
    let mod_id = r.string(MAX_ID_LEN)?;
    validate_id(&mod_id, "mod_id")?;
    let ability_id = r.string(MAX_ID_LEN)?;
    validate_id(&ability_id, "ability_id")?;
    let kind = AbilityTriggerKind::from_u8(r.u8()?)?;
    let flags = r.u8()?;
    if flags & !0b11 != 0 {
        return Err(Error::new("mod_ability: unknown flags"));
    }
    let item_id = if flags & 1 != 0 {
        let s = r.string(MAX_ID_LEN)?;
        validate_id(&s, "item_id")?;
        Some(s)
    } else {
        None
    };
    let slot = if flags & 2 != 0 { Some(r.u16()?) } else { None };
    if r.remaining() > 0 {
        return Err(Error::new("mod_ability: trailing bytes"));
    }
    Ok(AbilityActionPacket {
        mod_id,
        ability_id,
        item_id,
        slot,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_and_without_item_and_slot() {
        let cases = [
            AbilityActionPacket {
                mod_id: "relics".into(),
                ability_id: "relics:active_ability".into(),
                item_id: None,
                slot: None,
                kind: AbilityTriggerKind::CastStart,
            },
            AbilityActionPacket {
                mod_id: "ramcompat".into(),
                ability_id: "ramcompat:icicle".into(),
                item_id: Some("ramcompat:frost_robe".into()),
                slot: Some(3),
                kind: AbilityTriggerKind::Toggle,
            },
        ];
        for packet in cases {
            let bytes = encode(&packet).unwrap();
            let decoded = decode(&bytes).unwrap();
            assert_eq!(decoded, packet);
        }
    }

    #[test]
    fn rejects_empty_ids_unknown_kind_and_trailing_bytes() {
        assert!(
            encode(&AbilityActionPacket {
                mod_id: String::new(),
                ability_id: "a".into(),
                item_id: None,
                slot: None,
                kind: AbilityTriggerKind::Toggle,
            })
            .is_err()
        );
        let mut valid = encode(&AbilityActionPacket {
            mod_id: "relics".into(),
            ability_id: "active".into(),
            item_id: None,
            slot: None,
            kind: AbilityTriggerKind::CastEnd,
        })
        .unwrap();
        valid.push(1);
        assert!(decode(&valid).is_err());

        let mut bad_kind = Writer::new();
        bad_kind.string("relics");
        bad_kind.string("active");
        bad_kind.u8(9);
        bad_kind.u8(0);
        assert!(decode(&bad_kind.data).is_err());
    }
}
