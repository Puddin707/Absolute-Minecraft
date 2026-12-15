use super::*;

impl Game<'_> {
    /// The mods' say on a broken block's drops (`native_loot_drops`).
    pub(in crate::game) fn native_block_loot(
        &mut self,
        pos: [i32; 3],
        state: BlockStateId,
        player: Option<u128>,
        tool: Option<&ItemStack>,
        explosion: Option<f32>,
        drops: &mut Vec<ItemStack>,
    ) {
        let items = match &self.world_tables {
            Some(tables) => &tables.items,
            None => self.res.items(),
        };
        let table = items.block_loot_table(self.pack.assets.registry, state);
        if let Some(table_id) = table.as_deref() {
            let seed = self.world.game_time as u64
                ^ (pos[0] as u64).wrapping_mul(0x9E37_79B9)
                ^ (pos[2] as u64).wrapping_mul(0xBF58_476D);
            let mut rng = horizon_core::random::LegacyRandom::new(seed as i64);
            crate::game::mod_contracts::run_loot_modifiers(self, table_id, drops, &mut rng);
        }
        self.apply_artifacts_block_drops(state, tool, drops);
        if !mod_api::__private::listened(mod_api::HookId::LootDrops) {
            drops.retain(|stack| stack.count > 0 && &*stack.item != "minecraft:air");
            return;
        }
        let Ok(snapshot) = tool.try_into_api() else {
            return;
        };
        let Ok(state) = state.try_into_api() else {
            return;
        };
        let context = LootDrops::from(mod_api::__private::built::LootDrops {
            weapon: None,
            damage_source: None,
            table: table.as_deref().unwrap_or_default(),
            dimension: self.dim.id(),
            origin: pos.map(|c| f64::from(c) + 0.5),
            block: Some((pos, state)),
            entity: None,
            player,
            tool: snapshot.as_ref(),
            explosion,
            used: false,
        });
        self.native_loot_drops(&context, drops);
        drops.retain(|stack| stack.count > 0 && &*stack.item != "minecraft:air");
    }
    /// The mods' say on what a use drops (`LootDrops::used`): `table`
    /// is the loot table rolled, if any, and `player` the user, none for a
    /// dispenser.
    pub(in crate::game) fn native_use_drops(
        &mut self,
        table: &str,
        origin: [f64; 3],
        block: Option<([i32; 3], BlockStateId)>,
        entity: Option<(u32, &str)>,
        player: Option<u128>,
        tool: Option<&ItemStack>,
        drops: &mut Vec<ItemStack>,
    ) {
        if !table.is_empty() {
            let seed = self.world.game_time as u64
                ^ (origin[0].to_bits()).wrapping_mul(0x9E37_79B9)
                ^ (origin[2].to_bits()).wrapping_mul(0xBF58_476D);
            let mut rng = horizon_core::random::LegacyRandom::new(seed as i64);
            crate::game::mod_contracts::run_loot_modifiers(self, table, drops, &mut rng);
        }
        if !mod_api::__private::listened(mod_api::HookId::LootDrops) {
            drops.retain(|stack| stack.count > 0 && &*stack.item != "minecraft:air");
            return;
        }
        let Ok(snapshot) = tool.try_into_api() else {
            return;
        };
        let Ok(block) = block
            .map(|(pos, state)| state.try_into_api().map(|state| (pos, state)))
            .transpose()
        else {
            return;
        };
        let context = LootDrops::from(mod_api::__private::built::LootDrops {
            weapon: None,
            damage_source: None,
            table,
            dimension: self.dim.id(),
            origin,
            block,
            entity,
            player,
            tool: snapshot.as_ref(),
            explosion: None,
            used: true,
        });
        self.native_loot_drops(&context, drops);
        drops.retain(|stack| stack.count > 0 && &*stack.item != "minecraft:air");
    }
}
