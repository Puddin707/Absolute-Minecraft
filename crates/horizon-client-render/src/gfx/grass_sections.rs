//! Grassier Grass's per-section render range, LOD rings and refresh rules
//! (`GrassSectionCache`): which sections around the camera the grass cache builds,
//! how far each is simplified, and when a cached mesh is rebuilt.
//!
//! The cache itself (GPU buffers, dirty set, nearest-first build order) belongs to
//! the Grassier render pass; this module is the pure decision logic it asks.

/// The section window `GrassSectionCache` keeps meshes for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrassSectionRange {
    /// The camera's section coordinates (`SectionPos.blockToSectionCoord` of its floor).
    pub camera_section: [i32; 3],
    /// `(renderRadius + 15) / 16`.
    pub radius_sections: i32,
    /// `min(4, radiusSections)`: how many sections above and below the camera.
    pub vertical_sections: i32,
}

impl GrassSectionRange {
    /// `GrassSectionCache.MAX_VERTICAL_SECTIONS`.
    pub const MAX_VERTICAL_SECTIONS: i32 = 4;
    /// `GrassSectionCache.BUILD_BUDGET_PER_FRAME`: sections built or refreshed per frame.
    pub const BUILD_BUDGET_PER_FRAME: usize = 4;
    /// `GrassSectionCache.REFRESH_TICKS`: a non-empty mesh's lifetime before a moved camera
    /// asks for it again.
    pub const REFRESH_TICKS: i64 = 20;
    /// `GrassSectionCache.EMPTY_REFRESH_TICKS`.
    pub const EMPTY_REFRESH_TICKS: i64 = 100;
    /// `GrassSectionCache.REFRESH_MOVE_THRESHOLD_SQR`: the camera must have moved 4 blocks.
    pub const REFRESH_MOVE_THRESHOLD_SQR: f64 = 16.0;
    /// `GrassSectionCache.RANGE_SLOP_SECTIONS`: sections kept past the strict range.
    pub const RANGE_SLOP_SECTIONS: i32 = 2;
    /// `GrassGeometry.LOD_RING_SECTIONS_SQ`: section-distance rings for the LOD level.
    pub const LOD_RING_SECTIONS_SQ: [i32; 3] = [4, 25, 64];

    /// The window around `camera` (world position) for a configured render radius.
    pub fn new(camera: [f64; 3], render_radius: i32) -> Self {
        let radius_sections = (render_radius.max(0) + 15) / 16;
        let section = |v: f64| (v.floor() as i32) >> 4;
        Self {
            camera_section: [section(camera[0]), section(camera[1]), section(camera[2])],
            radius_sections,
            vertical_sections: Self::MAX_VERTICAL_SECTIONS.min(radius_sections),
        }
    }

    /// Every section of the range box in Java's walk order (x, then z, then y), keeping
    /// only those [`Self::in_range`] accepts. The cache plans and evicts over this.
    pub fn sections(&self) -> Vec<[i32; 3]> {
        let c = self.camera_section;
        let r = self.radius_sections;
        let v = self.vertical_sections;
        let mut out = Vec::new();
        for x in c[0] - r..=c[0] + r {
            for z in c[2] - r..=c[2] + r {
                for y in c[1] - v..=c[1] + v {
                    let section = [x, y, z];
                    if self.in_range(section) {
                        out.push(section);
                    }
                }
            }
        }
        out
    }

    /// `GrassSectionCache.inRange`: the vertical band first, then a circular horizontal
    /// range in sections.
    pub fn in_range(&self, section: [i32; 3]) -> bool {
        if (section[1] - self.camera_section[1]).abs() > self.vertical_sections {
            return false;
        }
        let dx = section[0] - self.camera_section[0];
        let dz = section[2] - self.camera_section[2];
        dx * dx + dz * dz <= self.radius_sections * self.radius_sections
    }

    /// `GrassGeometry.sectionLod`: the ring the section falls in horizontally, 0 (full
    /// detail) to 3. It is always 0 when distance LOD is off.
    pub fn lod(&self, section: [i32; 3], render_lod: bool) -> usize {
        if !render_lod {
            return 0;
        }
        let dx = section[0] - self.camera_section[0];
        let dz = section[2] - self.camera_section[2];
        let distance_sqr = dx * dx + dz * dz;
        Self::LOD_RING_SECTIONS_SQ
            .iter()
            .take_while(|&&ring| distance_sqr > ring)
            .count()
    }

    /// `GrassSectionCache.buildBudgeted`'s refresh decision: a dirty section, one whose
    /// LOD changed, or one built before the last `REFRESH_TICKS` (or `EMPTY_REFRESH_TICKS`
    /// when it drew nothing) once the camera moved `REFRESH_MOVE_THRESHOLD_SQR`.
    pub fn refresh_needed(
        &self,
        section: [i32; 3],
        render_lod: bool,
        mesh_lod: usize,
        dirty: bool,
        built_at_tick: i64,
        game_time: i64,
        camera_moved: bool,
        mesh_empty: bool,
    ) -> bool {
        if dirty {
            return true;
        }
        if mesh_lod != self.lod(section, render_lod) {
            return true;
        }
        let interval = if mesh_empty {
            Self::EMPTY_REFRESH_TICKS
        } else {
            Self::REFRESH_TICKS
        };
        camera_moved && game_time - built_at_tick >= interval
    }

    /// The square distance, in blocks, the camera must move before the cache re-asks
    /// sections for a rebuild.
    pub fn move_threshold(&self) -> f64 {
        Self::REFRESH_MOVE_THRESHOLD_SQR.sqrt()
    }
}

/// One cached section mesh's metadata (`GrassSectionMesh`): the LOD it was built for, the
/// tick it was built at, and whether it drew nothing (then it refreshes on the slower
/// interval).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GrassSectionMesh {
    pub lod: usize,
    pub built_at_tick: i64,
    pub empty: bool,
}

/// One section's built geometry: its blade vertices and the metadata the cache keys
/// refreshes on. A mesh with no vertices is "empty" and refreshes on the slower interval.
#[derive(Clone, Debug, Default)]
pub struct GrassSectionMeshData {
    pub vertices: Vec<crate::gfx::grass_blades::GrassBladeVertex>,
    pub lod: usize,
    pub built_at_tick: i64,
}

impl GrassSectionMeshData {
    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }
    /// Whole quads held: a quad is four vertices.
    pub fn quads(&self) -> u32 {
        (self.vertices.len() / 4) as u32
    }
    /// The cache metadata for this mesh.
    pub fn meta(&self) -> GrassSectionMesh {
        GrassSectionMesh {
            lod: self.lod,
            built_at_tick: self.built_at_tick,
            empty: self.is_empty(),
        }
    }
}

/// What the cache asks for this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrassSectionPlan {
    Build([i32; 3]),
    Refresh([i32; 3]),
}

/// The bookkeeping `GrassSectionCache` keeps: cached meshes, the dirty set, and the
/// nearest-first plan of what to build or refresh, at most four sections a frame.
#[derive(Clone, Debug, Default)]
pub struct GrassSectionCachePlan {
    meshes: std::collections::HashMap<[i32; 3], GrassSectionMesh>,
    dirty: std::collections::HashSet<[i32; 3]>,
}

impl GrassSectionCachePlan {
    pub fn len(&self) -> usize {
        self.meshes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.meshes.is_empty()
    }
    pub fn mesh(&self, section: [i32; 3]) -> Option<GrassSectionMesh> {
        self.meshes.get(&section).copied()
    }
    pub fn insert_mesh(&mut self, section: [i32; 3], mesh: GrassSectionMesh) {
        self.meshes.insert(section, mesh);
    }
    pub fn remove_mesh(&mut self, section: [i32; 3]) -> Option<GrassSectionMesh> {
        self.dirty.remove(&section);
        self.meshes.remove(&section)
    }
    pub fn mark_dirty(&mut self, section: [i32; 3]) {
        self.dirty.insert(section);
    }
    pub fn is_dirty(&self, section: [i32; 3]) -> bool {
        self.dirty.contains(&section)
    }

    /// `GrassSectionCache.evictOutOfRange`: drops the meshes (and their dirty marks) no
    /// longer in range, returning what it dropped so the caller can free their buffers.
    pub fn evict_out_of_range(&mut self, range: &GrassSectionRange) -> Vec<[i32; 3]> {
        let dropped: Vec<[i32; 3]> = self
            .meshes
            .keys()
            .copied()
            .filter(|section| !range.in_range(*section))
            .collect();
        for section in &dropped {
            self.meshes.remove(section);
            self.dirty.remove(section);
        }
        dropped
    }

    /// `GrassSectionCache.buildBudgeted`: walks the range box (x, then z, then y, as Java
    /// does), collects missing meshes to build and stale ones to refresh, sorts both
    /// nearest-first by section centre, then spends one shared budget of four, builds
    /// before refreshes, skipping builds the frustum does not show.
    pub fn plan(
        &mut self,
        range: &GrassSectionRange,
        render_lod: bool,
        camera: [f64; 3],
        game_time: i64,
        camera_moved: bool,
        mut visible: impl FnMut([i32; 3]) -> bool,
    ) -> Vec<GrassSectionPlan> {
        let mut to_build = Vec::new();
        let mut to_refresh = Vec::new();
        for section in range.sections() {
            match self.meshes.get(&section) {
                None => to_build.push(section),
                Some(mesh) => {
                    if self.dirty.contains(&section)
                        || mesh.lod != range.lod(section, render_lod)
                        || (camera_moved
                            && game_time - mesh.built_at_tick
                                >= if mesh.empty {
                                    GrassSectionRange::EMPTY_REFRESH_TICKS
                                } else {
                                    GrassSectionRange::REFRESH_TICKS
                                })
                    {
                        to_refresh.push(section);
                    }
                }
            }
        }
        let distance = |section: [i32; 3]| {
            let dx = (f64::from(section[0]) * 16.0 + 8.0) - camera[0];
            let dy = (f64::from(section[1]) * 16.0 + 8.0) - camera[1];
            let dz = (f64::from(section[2]) * 16.0 + 8.0) - camera[2];
            dx * dx + dy * dy + dz * dz
        };
        to_build.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
        to_refresh.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
        let mut plan = Vec::with_capacity(GrassSectionRange::BUILD_BUDGET_PER_FRAME);
        for section in to_build {
            if plan.len() >= GrassSectionRange::BUILD_BUDGET_PER_FRAME {
                break;
            }
            if !visible(section) {
                continue;
            }
            self.dirty.remove(&section);
            plan.push(GrassSectionPlan::Build(section));
        }
        for section in to_refresh {
            if plan.len() >= GrassSectionRange::BUILD_BUDGET_PER_FRAME {
                break;
            }
            self.dirty.remove(&section);
            plan.push(GrassSectionPlan::Refresh(section));
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_follows_render_radius_in_sections() {
        let range = GrassSectionRange::new([0.0, 64.0, 0.0], 160);
        assert_eq!(range.radius_sections, 10);
        assert_eq!(range.vertical_sections, 4);
        assert_eq!(range.camera_section, [0, 4, 0]);
        // A 16-block radius is one section wide, and the vertical band follows it.
        let small = GrassSectionRange::new([0.0, 64.0, 0.0], 16);
        assert_eq!((small.radius_sections, small.vertical_sections), (1, 1));
        // The camera section is the floored block over 16, also below zero.
        let negative = GrassSectionRange::new([-1.0, -17.0, 15.9], 160);
        assert_eq!(negative.camera_section, [-1, -2, 0]);
    }

    #[test]
    fn in_range_is_a_vertical_band_inside_a_circle() {
        let range = GrassSectionRange::new([0.0, 64.0, 0.0], 160);
        let at = |dx: i32, dy: i32, dz: i32| {
            range.in_range([
                range.camera_section[0] + dx,
                range.camera_section[1] + dy,
                dz,
            ])
        };
        assert!(at(0, 0, 0));
        assert!(at(10, 0, 0));
        assert!(!at(11, 0, 0));
        assert!(at(8, 0, 6));
        assert!(!at(8, 0, 7));
        assert!(at(0, 4, 0));
        assert!(!at(0, 5, 0));
        assert!(!at(0, -5, 0));
    }

    #[test]
    fn lod_follows_the_section_rings_and_the_setting() {
        let range = GrassSectionRange::new([0.0, 64.0, 0.0], 160);
        let sx = range.camera_section[0];
        let lod = |dx: i32| range.lod([sx + dx, 0, 0], true);
        assert_eq!(lod(0), 0);
        assert_eq!(lod(2), 0);
        assert_eq!(lod(3), 1);
        assert_eq!(lod(5), 1);
        assert_eq!(lod(6), 2);
        assert_eq!(lod(8), 2);
        assert_eq!(lod(9), 3);
        // Off: every section renders at full detail.
        assert_eq!(range.lod([sx + 9, 0, 0], false), 0);
    }

    #[test]
    fn refresh_needs_dirty_lod_or_an_old_mesh_after_moving() {
        let range = GrassSectionRange::new([0.0, 64.0, 0.0], 160);
        let section = [range.camera_section[0] + 2, 0, 0];
        let lod = range.lod(section, true);
        let ask = |dirty, mesh_lod, built, moved, empty| {
            range.refresh_needed(section, true, mesh_lod, dirty, built, 1000, moved, empty)
        };
        assert!(ask(true, lod, 999, false, false), "dirty always rebuilds");
        assert!(ask(false, lod + 1, 999, false, false), "a changed LOD");
        assert!(!ask(false, lod, 999, false, false));
        assert!(!ask(false, lod, 999, true, false), "too fresh to rebuild");
        assert!(!ask(false, lod, 981, true, false), "19 ticks is not enough");
        assert!(ask(false, lod, 980, true, false), "20 ticks after moving");
        assert!(!ask(false, lod, 901, true, true), "an empty mesh waits 100");
        assert!(ask(false, lod, 900, true, true));
        assert_eq!(range.move_threshold(), 4.0);
    }

    #[test]
    fn plan_builds_nearest_sections_first_within_budget() {
        let range = GrassSectionRange::new([0.0, 64.0, 0.0], 160);
        let camera = [0.5, 68.0, 0.5];
        let mut cache = GrassSectionCachePlan::default();
        let plan = cache.plan(&range, true, camera, 0, true, |_| true);
        assert_eq!(plan.len(), GrassSectionRange::BUILD_BUDGET_PER_FRAME);
        // The nearest section is the camera's own; all are in range.
        assert_eq!(plan[0], GrassSectionPlan::Build(range.camera_section));
        for step in &plan {
            let GrassSectionPlan::Build(section) = step else {
                panic!("a missing mesh is built");
            };
            assert!(range.in_range(*section));
        }
        // Nothing was cached yet, so the next frame asks for the same four again.
        assert!(cache.is_empty());
    }

    #[test]
    fn plan_skips_unseen_builds_and_spends_the_shared_budget() {
        // Three sections out, three up and down: enough for refreshes to compete.
        let range = GrassSectionRange::new([0.0, 64.0, 0.0], 48);
        let camera = [0.5, 68.0, 0.5];
        let mut cache = GrassSectionCachePlan::default();
        // Nothing visible: no builds planned.
        assert!(
            cache
                .plan(&range, true, camera, 0, true, |_| false)
                .is_empty()
        );
        let c = range.camera_section;
        let all: Vec<[i32; 3]> = (-3..=3)
            .flat_map(|dx| {
                (-3..=3)
                    .flat_map(move |dz| (-3..=3).map(move |dy| [c[0] + dx, c[1] + dy, c[2] + dz]))
            })
            .filter(|s| range.in_range(*s))
            .collect();
        assert!(all.len() > 21);
        for section in &all {
            cache.insert_mesh(
                *section,
                GrassSectionMesh {
                    lod: range.lod(*section, true),
                    built_at_tick: 0,
                    empty: false,
                },
            );
        }
        // Two cached sections turn dirty; one gets a stale LOD.
        let dirty = all[10];
        let stale = all[20];
        cache.mark_dirty(dirty);
        cache.insert_mesh(
            stale,
            GrassSectionMesh {
                lod: 99,
                built_at_tick: 0,
                empty: false,
            },
        );
        let plan = cache.plan(&range, true, camera, 0, false, |_| true);
        assert_eq!(plan.len(), 2);
        assert!(plan.contains(&GrassSectionPlan::Refresh(dirty)));
        assert!(plan.contains(&GrassSectionPlan::Refresh(stale)));
        assert!(
            !cache.is_dirty(dirty),
            "a planned refresh clears its dirty mark"
        );

        // Removing one mesh gives it a build, which takes the first slot; the dirty and
        // still-stale refreshes fill the rest of the shared budget.
        let missing = all[0];
        cache.remove_mesh(missing);
        cache.mark_dirty(dirty);
        let plan = cache.plan(&range, true, camera, 0, false, |_| true);
        assert!(plan.contains(&GrassSectionPlan::Build(missing)));
        assert!(plan.contains(&GrassSectionPlan::Refresh(dirty)));
        assert!(plan.contains(&GrassSectionPlan::Refresh(stale)));
        assert_eq!(plan.len(), 3);
    }

    #[test]
    fn section_mesh_data_reports_quads_and_cache_metadata() {
        use crate::gfx::grass_blades::GrassBladeVertex;
        let mut mesh = GrassSectionMeshData::default();
        assert!(mesh.is_empty());
        assert_eq!(mesh.quads(), 0);
        assert!(mesh.meta().empty);
        GrassBladeVertex::push_quad(
            &mut mesh.vertices,
            [[0.0; 3]; 4],
            [[0.0; 2]; 4],
            [[1.0; 3]; 4],
            [15, 15],
            [0.0; 2],
            1.0,
            false,
            0,
            0,
        );
        mesh.lod = 2;
        mesh.built_at_tick = 42;
        assert!(!mesh.is_empty());
        assert_eq!(mesh.quads(), 1);
        assert_eq!(
            mesh.meta(),
            GrassSectionMesh {
                lod: 2,
                built_at_tick: 42,
                empty: false
            }
        );
        // A partial quad is not counted as one.
        mesh.vertices.pop();
        assert_eq!(mesh.quads(), 0);
    }

    #[test]
    fn eviction_drops_sections_out_of_range_and_their_dirty_marks() {
        let range = GrassSectionRange::new([0.0, 64.0, 0.0], 16);
        let mut cache = GrassSectionCachePlan::default();
        let inside = range.camera_section;
        let outside = [inside[0] + 20, inside[1], inside[2]];
        cache.insert_mesh(inside, GrassSectionMesh::default());
        cache.insert_mesh(outside, GrassSectionMesh::default());
        cache.mark_dirty(outside);
        assert_eq!(cache.evict_out_of_range(&range), vec![outside]);
        assert_eq!(cache.len(), 1);
        assert!(cache.mesh(outside).is_none());
        assert!(!cache.is_dirty(outside));
    }
}
