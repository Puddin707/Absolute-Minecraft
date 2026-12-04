//! Typed, validated per-stack custom `DataComponent` storage for mods.
//!
//! All non-`minecraft:` per-stack components live in `StackData::other` (and
//! `!id` removal markers) and round-trip through vanilla NBT (`item_nbt`) and
//! Horizon's `Component::Nbt(Tag)` network transport (`horizon_protocol::item::custom`).
use crate::items::{ItemInfo, ItemStack};
use horizon_core::identifier::Identifier;
use horizon_core::nbt::{Compound, JavaString, Tag, validate_component_value};
use std::collections::BTreeMap;
use std::fmt;

/// Error returned when reading, validating, or updating a custom stack component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComponentError {
    InvalidId,
    InvalidValue(String),
}

impl fmt::Display for ComponentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId => f.write_str("invalid custom data component identifier"),
            Self::InvalidValue(reason) => write!(f, "invalid data component value: {reason}"),
        }
    }
}

impl std::error::Error for ComponentError {}

/// A strongly typed per-stack `DataComponent` serialized deterministically as NBT.
pub trait StackComponent: Sized {
    const ID: &'static str;
    fn to_tag(&self) -> Tag;
    fn from_tag(tag: &Tag) -> Option<Self>;
}

/// Validates a custom (non-`minecraft:`) namespaced component identifier.
pub fn validate_custom_component_id(id: &str) -> Result<(), ComponentError> {
    let parsed = Identifier::parse_namespaced(id).ok_or(ComponentError::InvalidId)?;
    if parsed.namespace() == "minecraft" {
        return Err(ComponentError::InvalidId);
    }
    Ok(())
}

/// Validates an opaque NBT value for network and disk component persistence.
pub fn validate_component_tag(tag: &Tag) -> Result<(), ComponentError> {
    validate_component_value(tag).map_err(ComponentError::InvalidValue)
}

/// Per-stack cooldown/duration state (ticks remaining / total cooldown).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StackCooldown {
    pub remaining_ticks: i32,
    pub total_ticks: i32,
}

impl StackComponent for StackCooldown {
    const ID: &'static str = "horizon:cooldown";

    fn to_tag(&self) -> Tag {
        Tag::compound([
            ("remaining_ticks", Tag::Int(self.remaining_ticks)),
            ("total_ticks", Tag::Int(self.total_ticks)),
        ])
    }

    fn from_tag(tag: &Tag) -> Option<Self> {
        let Tag::Compound(_) = tag else {
            return None;
        };
        let remaining_ticks = match tag.get("remaining_ticks") {
            Some(Tag::Int(v)) => *v,
            _ => return None,
        };
        let total_ticks = match tag.get("total_ticks") {
            Some(Tag::Int(v)) => *v,
            _ => 0,
        };
        Some(Self {
            remaining_ticks,
            total_ticks,
        })
    }
}

/// Per-ability research, level, and toggle state inside [`StackProgress`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StackAbilityState {
    pub researched: bool,
    pub level: u8,
    pub enabled: bool,
}

/// Per-stack leveling, XP, skill points, quality, and ability map (e.g. `relics:data`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct StackProgress {
    pub xp: u32,
    pub level: u8,
    pub points: u32,
    pub quality: u8,
    pub abilities: BTreeMap<String, StackAbilityState>,
}

impl StackComponent for StackProgress {
    const ID: &'static str = "horizon:progress";

    fn to_tag(&self) -> Tag {
        let mut abilities = Compound::new();
        for (name, state) in &self.abilities {
            abilities.insert(
                JavaString::from(name.as_str()),
                Tag::compound([
                    ("researched", Tag::Byte(i8::from(state.researched))),
                    ("level", Tag::Int(i32::from(state.level))),
                    ("enabled", Tag::Byte(i8::from(state.enabled))),
                ]),
            );
        }
        Tag::compound([
            ("xp", Tag::Int(self.xp.min(i32::MAX as u32) as i32)),
            ("level", Tag::Int(i32::from(self.level))),
            ("points", Tag::Int(self.points.min(i32::MAX as u32) as i32)),
            ("quality", Tag::Int(i32::from(self.quality))),
            ("abilities", Tag::Compound(abilities)),
        ])
    }

    fn from_tag(tag: &Tag) -> Option<Self> {
        let Tag::Compound(_) = tag else {
            return None;
        };
        let as_u32 = |t: Option<&Tag>| -> u32 {
            match t {
                Some(Tag::Int(v)) if *v >= 0 => *v as u32,
                Some(Tag::Long(v)) if *v >= 0 => (*v).min(i64::from(u32::MAX)) as u32,
                _ => 0,
            }
        };
        let as_u8 = |t: Option<&Tag>| -> u8 {
            match t {
                Some(Tag::Int(v)) => (*v).clamp(0, i32::from(u8::MAX)) as u8,
                Some(Tag::Byte(v)) => (*v).max(0) as u8,
                _ => 0,
            }
        };
        let mut abilities = BTreeMap::new();
        if let Some(Tag::Compound(map)) = tag.get("abilities") {
            for (k, v) in map {
                let Tag::Compound(_) = v else { continue };
                let researched = matches!(v.get("researched"), Some(Tag::Byte(b)) if *b != 0);
                let level = as_u8(v.get("level"));
                let enabled = match v.get("enabled") {
                    Some(Tag::Byte(b)) => *b != 0,
                    _ => true,
                };
                abilities.insert(
                    k.to_string_lossy(),
                    StackAbilityState {
                        researched,
                        level,
                        enabled,
                    },
                );
            }
        }
        Some(Self {
            xp: as_u32(tag.get("xp")),
            level: as_u8(tag.get("level")),
            points: as_u32(tag.get("points")),
            quality: as_u8(tag.get("quality")),
            abilities,
        })
    }
}

/// Per-stack boolean toggle/mode flags.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct StackFlags(pub BTreeMap<String, bool>);

impl StackComponent for StackFlags {
    const ID: &'static str = "horizon:flags";

    fn to_tag(&self) -> Tag {
        let mut map = Compound::new();
        for (k, &v) in &self.0 {
            map.insert(JavaString::from(k.as_str()), Tag::Byte(i8::from(v)));
        }
        Tag::Compound(map)
    }

    fn from_tag(tag: &Tag) -> Option<Self> {
        let Tag::Compound(map) = tag else {
            return None;
        };
        let mut flags = BTreeMap::new();
        for (k, v) in map {
            if let Tag::Byte(b) = v {
                flags.insert(k.to_string_lossy(), *b != 0);
            }
        }
        Some(Self(flags))
    }
}

/// Per-stack world target / anchor position (used by waystones, return positions, etc.).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StackPos {
    pub dimension: Option<String>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub block_pos: Option<[i32; 3]>,
    pub waystone_id: Option<u64>,
    pub label: Option<String>,
}

fn canonical_coord(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

impl StackComponent for StackPos {
    const ID: &'static str = "horizon:pos";

    fn to_tag(&self) -> Tag {
        let mut map = Compound::new();
        if let Some(dim) = &self.dimension {
            map.insert(
                JavaString::from("dimension"),
                Tag::String(dim.as_str().into()),
            );
        }
        map.insert(
            JavaString::from("x"),
            Tag::Double(canonical_coord(self.x).to_bits()),
        );
        map.insert(
            JavaString::from("y"),
            Tag::Double(canonical_coord(self.y).to_bits()),
        );
        map.insert(
            JavaString::from("z"),
            Tag::Double(canonical_coord(self.z).to_bits()),
        );
        if let Some([bx, by, bz]) = self.block_pos {
            map.insert(
                JavaString::from("block_pos"),
                Tag::List(vec![Tag::Int(bx), Tag::Int(by), Tag::Int(bz)]),
            );
        }
        if let Some(id) = self.waystone_id {
            map.insert(JavaString::from("waystone_id"), Tag::Long(id as i64));
        }
        if let Some(label) = &self.label {
            map.insert(
                JavaString::from("label"),
                Tag::String(label.as_str().into()),
            );
        }
        Tag::Compound(map)
    }

    fn from_tag(tag: &Tag) -> Option<Self> {
        let Tag::Compound(_) = tag else {
            return None;
        };
        let coord = |key: &str| match tag.get(key) {
            Some(Tag::Double(bits)) => {
                let v = f64::from_bits(*bits);
                v.is_finite().then_some(v)
            }
            _ => None,
        };
        let x = coord("x")?;
        let y = coord("y")?;
        let z = coord("z")?;
        let dimension = match tag.get("dimension") {
            Some(Tag::String(s)) => Some(s.to_string_lossy()),
            _ => None,
        };
        let block_pos = match tag.get("block_pos") {
            Some(Tag::List(items)) if items.len() == 3 => match (&items[0], &items[1], &items[2]) {
                (Tag::Int(a), Tag::Int(b), Tag::Int(c)) => Some([*a, *b, *c]),
                _ => None,
            },
            _ => None,
        };
        let waystone_id = match tag.get("waystone_id") {
            Some(Tag::Long(v)) => Some(*v as u64),
            _ => None,
        };
        let label = match tag.get("label") {
            Some(Tag::String(s)) => Some(s.to_string_lossy()),
            _ => None,
        };
        Some(Self {
            dimension,
            x,
            y,
            z,
            block_pos,
            waystone_id,
            label,
        })
    }
}

impl ItemStack {
    /// Reads custom component `id`, checking `!{id}` removal markers, stack overrides, and item defaults.
    pub fn custom_component<'a>(&'a self, id: &str, info: Option<&'a ItemInfo>) -> Option<&'a Tag> {
        if let Some(data) = self.data() {
            let removal = format!("!{id}");
            if data.other(&removal).is_some() {
                return None;
            }
            if let Some(tag) = data.other(id) {
                return Some(tag);
            }
        }
        info.and_then(|item| item.custom_components.get(id))
    }

    /// Returns whether the effective stack carries custom component `id`.
    pub fn has_custom_component(&self, id: &str, info: Option<&ItemInfo>) -> bool {
        self.custom_component(id, info).is_some()
    }

    /// Sets custom (non-`minecraft:`) component `id`, validating both the id and NBT payload,
    /// clearing any `!{id}` removal marker, and eliding patches equal to the prototype default.
    pub fn set_custom_component(
        &mut self,
        id: &str,
        value: Tag,
        info: Option<&ItemInfo>,
    ) -> Result<(), ComponentError> {
        validate_custom_component_id(id)?;
        validate_component_tag(&value)?;
        let removal = format!("!{id}");
        if let Some(data) = self.extra.as_deref_mut() {
            data.set_other(&removal, None);
        }
        if info.and_then(|item| item.custom_components.get(id)) == Some(&value) {
            if let Some(data) = self.extra.as_deref_mut() {
                data.set_other(id, None);
            }
        } else {
            self.data_mut().set_other(id, Some(value));
        }
        self.tidy();
        Ok(())
    }

    /// Removes custom (non-`minecraft:`) component `id`, writing `!{id}` only if the prototype sets it.
    pub fn remove_custom_component(
        &mut self,
        id: &str,
        info: Option<&ItemInfo>,
    ) -> Result<(), ComponentError> {
        validate_custom_component_id(id)?;
        let removal = format!("!{id}");
        if let Some(data) = self.extra.as_deref_mut() {
            data.set_other(id, None);
        }
        if info.is_some_and(|item| item.custom_components.contains_key(id)) {
            self.data_mut()
                .set_other(&removal, Some(Tag::compound(Vec::<(&str, Tag)>::new())));
        } else if let Some(data) = self.extra.as_deref_mut() {
            data.set_other(&removal, None);
        }
        self.tidy();
        Ok(())
    }

    /// Decodes a typed [`StackComponent`] from this stack (or its prototype default).
    pub fn get_typed_component<T: StackComponent>(&self, info: Option<&ItemInfo>) -> Option<T> {
        self.custom_component(T::ID, info).and_then(T::from_tag)
    }

    /// Encodes and stores a typed [`StackComponent`] on this stack.
    pub fn set_typed_component<T: StackComponent>(
        &mut self,
        value: &T,
        info: Option<&ItemInfo>,
    ) -> Result<(), ComponentError> {
        self.set_custom_component(T::ID, value.to_tag(), info)
    }

    /// Removes a typed [`StackComponent`] from this stack.
    pub fn remove_typed_component<T: StackComponent>(
        &mut self,
        info: Option<&ItemInfo>,
    ) -> Result<(), ComponentError> {
        self.remove_custom_component(T::ID, info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_nbt::{item_from_nbt, item_to_nbt};
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    fn hash_of(stack: &ItemStack) -> u64 {
        let mut h = DefaultHasher::new();
        stack.hash(&mut h);
        h.finish()
    }

    #[test]
    fn typed_components_roundtrip_through_item_nbt() {
        let mut stack = ItemStack::new("minecraft:diamond", 1);

        let cooldown = StackCooldown {
            remaining_ticks: 45,
            total_ticks: 100,
        };
        stack.set_typed_component(&cooldown, None).unwrap();

        let mut abilities = BTreeMap::new();
        abilities.insert(
            "shadow_step".to_owned(),
            StackAbilityState {
                researched: true,
                level: 3,
                enabled: true,
            },
        );
        let progress = StackProgress {
            xp: 250,
            level: 4,
            points: 2,
            quality: 7,
            abilities,
        };
        stack.set_typed_component(&progress, None).unwrap();

        let mut flags_map = BTreeMap::new();
        flags_map.insert("active".to_owned(), true);
        flags_map.insert("muted".to_owned(), false);
        let flags = StackFlags(flags_map);
        stack.set_typed_component(&flags, None).unwrap();

        let pos = StackPos {
            dimension: Some("minecraft:overworld".to_owned()),
            x: 12.5,
            y: 64.0,
            z: -33.25,
            block_pos: Some([12, 64, -34]),
            waystone_id: Some(987_654_321),
            label: Some("Home".to_owned()),
        };
        stack.set_typed_component(&pos, None).unwrap();

        let nbt = item_to_nbt(&stack);
        let restored = item_from_nbt(&nbt).unwrap();
        assert_eq!(restored, stack);
        assert_eq!(
            restored.get_typed_component::<StackCooldown>(None),
            Some(cooldown)
        );
        assert_eq!(
            restored.get_typed_component::<StackProgress>(None),
            Some(progress)
        );
        assert_eq!(
            restored.get_typed_component::<StackFlags>(None),
            Some(flags)
        );
        assert_eq!(restored.get_typed_component::<StackPos>(None), Some(pos));
    }

    #[test]
    fn stack_equality_and_hash_distinguish_per_stack_components() {
        let mut a = ItemStack::new("minecraft:compass", 1);
        let mut b = ItemStack::new("minecraft:compass", 1);
        let mut c = ItemStack::new("minecraft:compass", 1);

        let mut fa = BTreeMap::new();
        fa.insert("a".to_owned(), true);
        fa.insert("b".to_owned(), false);
        a.set_typed_component(&StackFlags(fa), None).unwrap();

        let mut fb = BTreeMap::new();
        fb.insert("b".to_owned(), false);
        fb.insert("a".to_owned(), true);
        b.set_typed_component(&StackFlags(fb), None).unwrap();

        let mut fc = BTreeMap::new();
        fc.insert("a".to_owned(), false);
        fc.insert("b".to_owned(), false);
        c.set_typed_component(&StackFlags(fc), None).unwrap();

        assert_eq!(a, b);
        assert_eq!(hash_of(&a), hash_of(&b));
        assert_ne!(a, c);
        assert_ne!(hash_of(&a), hash_of(&c));
    }

    #[test]
    fn custom_component_validation_and_prototype_elision() {
        let mut info = ItemInfo::default();
        let default_tag = StackCooldown {
            remaining_ticks: 0,
            total_ticks: 20,
        }
        .to_tag();
        info.custom_components
            .insert(StackCooldown::ID.to_owned(), default_tag.clone());

        let mut stack = ItemStack::new("test:charm", 1);
        assert_eq!(
            stack.get_typed_component::<StackCooldown>(Some(&info)),
            Some(StackCooldown {
                remaining_ticks: 0,
                total_ticks: 20,
            })
        );

        // Reject invalid IDs and invalid NBT (-0.0, non-canonical NaN, Tag::End) without mutating stack.
        assert_eq!(
            stack.set_custom_component("minecraft:custom_data", Tag::Int(1), Some(&info)),
            Err(ComponentError::InvalidId)
        );
        assert_eq!(
            stack.set_custom_component("not_namespaced", Tag::Int(1), Some(&info)),
            Err(ComponentError::InvalidId)
        );
        assert!(matches!(
            stack.set_custom_component("mod:bad", Tag::End, Some(&info)),
            Err(ComponentError::InvalidValue(_))
        ));
        assert!(matches!(
            stack.set_custom_component("mod:bad", Tag::Double((-0.0f64).to_bits()), Some(&info)),
            Err(ComponentError::InvalidValue(_))
        ));
        assert!(matches!(
            stack.set_custom_component(
                "mod:bad",
                Tag::Double(0x7ff0_0000_0000_0001u64),
                Some(&info)
            ),
            Err(ComponentError::InvalidValue(_))
        ));
        assert!(stack.data().is_none());

        // Setting a non-default creates a patch; removing writes `!id`; setting back to default elides patch.
        stack
            .set_typed_component(
                &StackCooldown {
                    remaining_ticks: 10,
                    total_ticks: 20,
                },
                Some(&info),
            )
            .unwrap();
        assert!(stack.data().is_some());

        stack
            .remove_typed_component::<StackCooldown>(Some(&info))
            .unwrap();
        assert!(!stack.has_custom_component(StackCooldown::ID, Some(&info)));
        assert!(
            stack
                .data()
                .and_then(|d| d.other("!horizon:cooldown"))
                .is_some()
        );

        stack
            .set_typed_component(
                &StackCooldown {
                    remaining_ticks: 0,
                    total_ticks: 20,
                },
                Some(&info),
            )
            .unwrap();
        assert!(stack.data().is_none());
    }
}
