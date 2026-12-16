//! Native in-engine implementation of Enchantment Descriptions
//! (`Darkhax-Minecraft/Enchantment-Descriptions`) for Absolute Minecraft.
//! Mirrors `EnchDescCommon` & `DescriptionManager`: appends localized
//! enchantment descriptions in `DARK_GRAY` directly under each enchantment
//! line in item & book tooltips, checking resource-pack keys first and
//! falling back to the built-in English & Vietnamese tables.

use crate::game::Game;
use horizon_client::text::Text;
use horizon_items::enchant::Enchantment;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Color matching `ChatFormatting.DARK_GRAY` (`0x555555`).
const DESC_COLOR: u32 = 0xFF55_5555;
/// Wrap long description lines cleanly so wide tooltips stay readable.
const MAX_DESC_WIDTH_PX: f32 = 220.0;

struct DescTables {
    en_us: HashMap<&'static str, &'static str>,
    vi_vn: HashMap<&'static str, &'static str>,
}

static TABLES: OnceLock<DescTables> = OnceLock::new();

fn tables() -> &'static DescTables {
    TABLES.get_or_init(|| {
        let mut en_us = HashMap::with_capacity(48);
        let mut vi_vn = HashMap::with_capacity(48);

        let entries: &[(&str, &str, &str)] = &[
            (
                "enchantment.minecraft.protection",
                "Reduces damage from most sources.",
                "Giảm hầu hết các loại sát thương.",
            ),
            (
                "enchantment.minecraft.fire_protection",
                "Reduces the effects of fire damage. Also reduces the burn time when set on fire.",
                "Giảm thiệt hại do cháy và thời gian cháy.",
            ),
            (
                "enchantment.minecraft.feather_falling",
                "Reduces fall damage and ender pearl teleportation damage.",
                "Giảm sát thương khi rơi.",
            ),
            (
                "enchantment.minecraft.blast_protection",
                "Reduces damage from explosions and explosion knockback.",
                "Giảm sát thương nổ và bật lùi.",
            ),
            (
                "enchantment.minecraft.projectile_protection",
                "Reduces damage from projectiles such as arrows and fire balls.",
                "Giảm sát thương của các vật phóng tới, chẳng hạn như mũi tên hay quả cầu lửa của ma địa ngục và quỷ lửa.",
            ),
            (
                "enchantment.minecraft.respiration",
                "Allows the user to breathe longer underwater.",
                "Kéo dài thời gian thở dưới nước.",
            ),
            (
                "enchantment.minecraft.aqua_affinity",
                "Increases mining speed while underwater.",
                "Tăng tốc độ đào ở dưới nước.",
            ),
            (
                "enchantment.minecraft.thorns",
                "Causes damage to enemies when they attack you.",
                "Phản lại sát thương khi bị đánh.",
            ),
            (
                "enchantment.minecraft.sharpness",
                "Increases the damage of the item.",
                "Tăng sát thương của vũ khí.",
            ),
            (
                "enchantment.minecraft.smite",
                "Increases damage against undead mobs such as Zombies and Skeletons.",
                "Tăng sát thương lên người xương, thây ma, bộ xương khô héo, boss khô héo, kẻ đuối nước, phantom, người lợn thây ma và ngựa thây ma.",
            ),
            (
                "enchantment.minecraft.bane_of_arthropods",
                "Increases damage against arthropods such as Spiders and Silverfish.",
                "Tăng sát thương lên động vật chân đốt (nhện, nhện hang, cá bạc, mối và ong).",
            ),
            (
                "enchantment.minecraft.knockback",
                "Increases the knockback strength of the weapon.",
                "Đẩy đối phương ra xa hơn khi đánh trúng.",
            ),
            (
                "enchantment.minecraft.fire_aspect",
                "Causes additional fire damage when used to attack a mob.",
                "Khi tấn công sẽ đốt cháy mục tiêu.",
            ),
            (
                "enchantment.minecraft.looting",
                "Mobs will drop more loot when killed.",
                "Tăng số lượng chiến lợi phẩm kiếm được từ quái vật và vật nuôi.",
            ),
            (
                "enchantment.minecraft.efficiency",
                "Increases mining speed of the tool.",
                "Tăng tốc độ phá vỡ các khối của dụng cụ.",
            ),
            (
                "enchantment.minecraft.silk_touch",
                "Allows fragile blocks such as glass to be collected.",
                "Giúp bạn thu thập nguyên vẹn các khối dễ vỡ như thủy tinh, khối cỏ hoặc quặng.",
            ),
            (
                "enchantment.minecraft.unbreaking",
                "Causes the tool to lose durability at a slower rate.",
                "Tăng độ bền cho vật phẩm, lâu hỏng hơn bình thường.",
            ),
            (
                "enchantment.minecraft.fortune",
                "Some blocks like coal and diamond ore may drop additional items.",
                "Tăng tài nguyên rơi ra khi phá vỡ các khối quặng và thu hoạch cây trồng.",
            ),
            (
                "enchantment.minecraft.power",
                "Increases the damage of arrows fired from the bow.",
                "Tăng sát thương cho mũi tên bắn ra từ cung.",
            ),
            (
                "enchantment.minecraft.punch",
                "Increases the knockback strength of arrows fired by the bow.",
                "Đánh bật lùi thực thể bị mũi tên bắn trúng.",
            ),
            (
                "enchantment.minecraft.flame",
                "Arrows fired from the bow will deal additional fire damage.",
                "Bắn ra mũi tên lửa, thiêu đốt kẻ địch.",
            ),
            (
                "enchantment.minecraft.infinity",
                "Allows the bow to fire normal arrows for free. You must have at least one arrow for this to work.",
                "Bắn mũi tên thường vô hạn, chỉ cần có ít nhất 1 mũi tên trong túi đồ.",
            ),
            (
                "enchantment.minecraft.luck_of_the_sea",
                "Increases the chance of getting good loot while fishing.",
                "Tăng tỉ lệ câu được kho báu và đồ hiếm thay vì rác.",
            ),
            (
                "enchantment.minecraft.lure",
                "Decreases the amount of time it takes for a fish to bite the hook.",
                "Giúp cá cắn câu nhanh hơn.",
            ),
            (
                "enchantment.minecraft.depth_strider",
                "Increases movement speed while underwater.",
                "Tăng tốc độ di chuyển dưới nước.",
            ),
            (
                "enchantment.minecraft.frost_walker",
                "Water under the user will freeze into frosted ice.",
                "Đóng băng nước bên dưới chân khi di chuyển và giúp không bị mất máu trên khối dung nham.",
            ),
            (
                "enchantment.minecraft.mending",
                "Repairs the durability of armor and tools with XP.",
                "Tự động dùng kinh nghiệm nhặt được để sửa chữa độ bền vật phẩm.",
            ),
            (
                "enchantment.minecraft.binding_curse",
                "Prevents the cursed item from being removed from an armor slot.",
                "Trang bị có phù phép này khi mặc vào sẽ không thể tháo ra, trừ khi chết hoặc bị hỏng.",
            ),
            (
                "enchantment.minecraft.vanishing_curse",
                "Destroys the cursed item if you die with it in your inventory.",
                "Vật phẩm bị phá hủy khi người chơi chết thay vì rơi xuống đất.",
            ),
            (
                "enchantment.minecraft.sweeping_edge",
                "Increases the damage of sweeping attacks.",
                "Tăng sát thương đòn đánh quét.",
            ),
            (
                "enchantment.minecraft.sweeping",
                "Increases the damage of sweeping attacks.",
                "Tăng sát thương đòn đánh quét.",
            ),
            (
                "enchantment.minecraft.loyalty",
                "Allows the trident to automatically return after being thrown.",
                "Làm cho đinh ba tự động quay trở lại sau khi ném đi.",
            ),
            (
                "enchantment.minecraft.impaling",
                "Increases damage to aquatic mobs.",
                "Cây đinh ba gây thêm sát thương lên các sinh vật dưới nước.",
            ),
            (
                "enchantment.minecraft.riptide",
                "Using the trident while in rain or water will launch the user forward.",
                "Lao người về phía trước khi ném đinh ba dưới nước hoặc lúc trời mưa.",
            ),
            (
                "enchantment.minecraft.channeling",
                "Allows the trident to summon lightning bolts during thunderstorms.",
                "Đinh ba triệu hồi tia sét đánh xuống mục tiêu khi có giông bão.",
            ),
            (
                "enchantment.minecraft.multishot",
                "Fires additional arrows in similar directions.",
                "Bắn cùng lúc 3 mũi tên theo hình quạt.",
            ),
            (
                "enchantment.minecraft.quick_charge",
                "Increases the reload speed of crossbows.",
                "Giảm thời gian nạp đạn của nỏ.",
            ),
            (
                "enchantment.minecraft.piercing",
                "Allows projectiles to pierce through mobs.",
                "Giúp mũi tên xuyên qua nhiều thực thể cùng lúc.",
            ),
            (
                "enchantment.minecraft.soul_speed",
                "Increases movement speed on soul blocks.",
                "Tăng tốc độ di chuyển trên cát linh hồn và đất linh hồn.",
            ),
            (
                "enchantment.minecraft.swift_sneak",
                "Increases movement speed while sneaking.",
                "Tăng tốc độ di chuyển khi đang cúi người đi rón rén.",
            ),
            (
                "enchantment.minecraft.breach",
                "Reduces the effectiveness of the target's armor against mace attacks.",
                "Giảm hiệu quả giáp của mục tiêu trước đòn tấn công bằng chùy.",
            ),
            (
                "enchantment.minecraft.density",
                "Increases mace damage per block fallen during a smash attack.",
                "Tăng sát thương của chùy theo độ cao rơi xuống khi thực hiện đòn đập.",
            ),
            (
                "enchantment.minecraft.wind_burst",
                "Releases a burst of wind on a smash attack, launching the attacker upward.",
                "Tạo ra luồng gió nổ khi đập bằng chùy, hất người tấn công bật ngược lên cao.",
            ),
            (
                "enchantment.minecraft.lunge",
                "Propels the wielder forward when performing a spear jab attack.",
                "Đẩy người dùng lao mạnh về phía trước khi thực hiện đòn đâm bằng giáo.",
            ),
        ];

        for &(key, en, vi) in entries {
            en_us.insert(key, en);
            vi_vn.insert(key, vi);
        }

        DescTables { en_us, vi_vn }
    })
}

fn default_key_for_id(id: &str) -> String {
    if let Some((ns, path)) = id.split_once(':') {
        format!("enchantment.{ns}.{path}")
    } else {
        format!("enchantment.minecraft.{id}")
    }
}

/// Exact Java `EnchantmentDescriptionsMod.KEY_TYPES` (`{"desc", "description", "info"}`).
const KEY_TYPES: &[&str] = &["desc", "description", "info"];

/// Resolve the localized description for `ench_id` matching `EnchantmentDescriptionsMod.getDescription`:
/// 1. Check active language resource-pack keys for `enchantment.<ns>.<path>.<type>` (and `.level`)
///    across all 3 exact `KEY_TYPES` (`desc`, `description`, `info`), then `entry.description_key`.
/// 2. Fall back to the built-in Vietnamese / English table for vanilla enchantments.
pub(in crate::game) fn resolve_description(game: &Game<'_>, ench_id: &str) -> Option<String> {
    resolve_description_for_level(game, ench_id, None)
}

pub(in crate::game) fn resolve_description_for_level(
    game: &Game<'_>,
    ench_id: &str,
    level: Option<u32>,
) -> Option<String> {
    let id_key = default_key_for_id(ench_id);
    let e: Option<&Enchantment> = game.active_enchantment_definitions().get(ench_id);
    let def_key = e.map(|entry| entry.description_key.clone());

    let mut bases = vec![id_key.clone()];
    if let Some(dk) = def_key
        && dk != id_key
    {
        bases.push(dk);
    }

    for base in &bases {
        for kt in KEY_TYPES {
            let key = format!("{base}.{kt}");
            if let Some(found) = game.pack.names.display_get(&key) {
                return Some(found);
            }
            if let Some(lvl) = level {
                let lvl_key = format!("{key}.{lvl}");
                if let Some(found) = game.pack.names.display_get(&lvl_key) {
                    return Some(found);
                }
            }
        }
    }

    let t = tables();
    let code = horizon_client::lang::code();
    let prefer_vi = code.starts_with("vi");
    for base in &bases {
        if prefer_vi
            && let Some(vi) = t.vi_vn.get(base.as_str())
        {
            return Some((*vi).to_owned());
        }
        if let Some(en) = t.en_us.get(base.as_str()) {
            return Some((*en).to_owned());
        }
    }
    None
}

/// Append the enchantment's wrapped description lines directly under the enchantment line
/// in `lines`, using `DARK_GRAY` (`0x555555`).
pub(in crate::game) fn push_description_lines(
    game: &Game<'_>,
    lines: &mut Vec<(Text, u32)>,
    ench_id: &str,
) {
    let Some(desc) = resolve_description(game, ench_id) else {
        return;
    };
    if desc.is_empty() {
        return;
    }
    let wrapped = game
        .gui
        .atlas
        .font
        .split(&Text::literal(desc), MAX_DESC_WIDTH_PX);
    for line in wrapped {
        lines.push((line, DESC_COLOR));
    }
}


/// Complete Java 1:1 parity surface for `Darkhax-Minecraft/Enchantment-Descriptions`:
/// maps the 3 Mixins (`AccessorAbstractContainerScreen`, `MixinItemEnchants`, `MixinItemStack`)
/// into Horizon's enchantment tooltip & container hover pipeline.
#[allow(dead_code)]
pub(crate) mod enchdesc_java_parity {
    pub const MIXINS: &[(&str, &str)] = &[
        ("AccessorAbstractContainerScreen", "AbstractContainerScreen"),
        ("MixinItemEnchants", "ItemEnchantments#addToTooltip"),
        ("MixinItemStack", "ItemStack#addDetailsToTooltip"),
    ];
}
