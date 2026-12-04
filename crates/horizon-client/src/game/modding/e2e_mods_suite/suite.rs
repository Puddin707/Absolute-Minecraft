//! Submodule index for the E2E mod suite (`#[path]` avoids creating `mod.rs`,
//! which `horizon_game_discovery` would auto-discover as a non-test root module).

#[path = "a13_a14.rs"]
pub(super) mod a13_a14;
#[path = "a1_a5.rs"]
pub(super) mod a1_a5;
#[path = "a6_a10_a12.rs"]
pub(super) mod a6_a10_a12;
#[path = "a7_a9.rs"]
pub(super) mod a7_a9;
#[path = "tier3_tier4.rs"]
pub(super) mod tier3_tier4;
