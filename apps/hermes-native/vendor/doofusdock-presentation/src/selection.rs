//! Generic transient selection over transformed scene hits.
//!
//! Selection IDs are supplied by the application; pointer coordinates are resolved through the
//! existing `SceneFrame` inverse transform and clipping path before the host maps panel-local
//! coordinates to one of those IDs. This never changes the canonical layout or app data.

use crate::{SceneFrame, SceneHit, ScenePoint, SceneRect};
use doofusdock_core::DockResult;
use std::collections::BTreeSet;

/// How a resolved application item updates the current transient selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionOperation {
    /// Replace the selection with the hit item; clicking empty space clears it.
    Replace,
    /// Add the hit item without changing the other selected items.
    Add,
    /// Toggle membership of the hit item.
    Toggle,
    /// Remove the hit item and leave other selections intact.
    Remove,
}

/// How app-owned item bounds relate to a marquee rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarqueeMatch {
    /// Select an item when its bounds overlap any part of the marquee.
    Intersects,
    /// Select an item only when the marquee fully contains its bounds.
    FullyContains,
}

/// Revision-bound operation requested for one marquee gesture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneMarqueeRequest {
    pub bounds: SceneRect,
    pub revision: u64,
    pub generation: u64,
    pub operation: SelectionOperation,
    pub matching: MarqueeMatch,
}

/// Result of mapping one world-space point through the current scene and selection model.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneSelectionUpdate<K> {
    pub hit: Option<SceneHit>,
    pub selected: BTreeSet<K>,
    pub revision: u64,
    pub changed: bool,
}

/// Host-neutral multi-selection state keyed by application-owned stable IDs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SceneSelectionModel<K> {
    revision: Option<u64>,
    selected: BTreeSet<K>,
}

impl<K: Ord + Clone> SceneSelectionModel<K> {
    pub fn selected(&self) -> &BTreeSet<K> {
        &self.selected
    }

    /// Read selection only when it belongs to the requested canonical scene revision.
    pub fn selected_for_revision(&self, revision: u64) -> Option<&BTreeSet<K>> {
        (self.revision == Some(revision)).then_some(&self.selected)
    }

    /// Resolve a world-space pointer through transformed/clipped scene hit testing, then let the
    /// application map the resulting panel-local coordinates to its own stable selectable ID.
    pub fn apply_at(
        &mut self,
        frame: &SceneFrame,
        point: ScenePoint,
        revision: u64,
        generation: u64,
        operation: SelectionOperation,
        resolve_item: impl FnMut(&SceneHit) -> Option<K>,
    ) -> DockResult<SceneSelectionUpdate<K>> {
        let hit = frame.hit_test_detail(point, revision, generation)?;
        Ok(self.apply_hit(hit, revision, operation, resolve_item))
    }

    /// Apply an already-resolved `SceneHit`, for hosts that route through optional shape/path
    /// masks or `ScenePointerRouter`. The supplied hit must come from the current revision-bound
    /// scene frame; `apply_at` performs that validation itself for the rectangular default path.
    pub fn apply_hit(
        &mut self,
        hit: Option<SceneHit>,
        revision: u64,
        operation: SelectionOperation,
        mut resolve_item: impl FnMut(&SceneHit) -> Option<K>,
    ) -> SceneSelectionUpdate<K> {
        let before = self.selected.clone();
        let revision_changed = self.revision != Some(revision);
        if revision_changed {
            self.selected.clear();
            self.revision = Some(revision);
        }
        let item = hit.as_ref().and_then(&mut resolve_item);
        match operation {
            SelectionOperation::Replace => {
                self.selected.clear();
                if let Some(item) = item {
                    self.selected.insert(item);
                }
            }
            SelectionOperation::Add => {
                if let Some(item) = item {
                    self.selected.insert(item);
                }
            }
            SelectionOperation::Toggle => {
                if let Some(item) = item
                    && !self.selected.remove(&item)
                {
                    self.selected.insert(item);
                }
            }
            SelectionOperation::Remove => {
                if let Some(item) = item {
                    self.selected.remove(&item);
                }
            }
        }
        SceneSelectionUpdate {
            hit,
            selected: self.selected.clone(),
            revision,
            changed: revision_changed || before != self.selected,
        }
    }

    /// Apply a marquee selection using app-owned selectable item bounds in world coordinates.
    ///
    /// The frame's revision/generation is checked before any state changes. Every marquee and
    /// item bound is validated before the selection is updated, so malformed geometry cannot
    /// partially apply. Hosts remain responsible for producing bounds that represent their
    /// actual content and account for clipping/occlusion where required.
    pub fn apply_marquee(
        &mut self,
        frame: &SceneFrame,
        request: SceneMarqueeRequest,
        items: impl IntoIterator<Item = (K, SceneRect)>,
    ) -> DockResult<SceneSelectionUpdate<K>> {
        let SceneMarqueeRequest {
            bounds: marquee,
            revision,
            generation,
            operation,
            matching,
        } = request;
        marquee.validate()?;
        // hit_test_detail performs the canonical revision and presentation-generation check;
        // the returned hit is intentionally ignored because a marquee may start in empty space.
        let _ = frame.hit_test_detail(
            ScenePoint {
                x: marquee.x,
                y: marquee.y,
            },
            revision,
            generation,
        )?;

        let mut matched = BTreeSet::new();
        for (id, bounds) in items {
            bounds.validate()?;
            if marquee_matches(marquee, bounds, matching) {
                matched.insert(id);
            }
        }

        let before = self.selected.clone();
        let revision_changed = self.revision != Some(revision);
        if revision_changed {
            self.selected.clear();
            self.revision = Some(revision);
        }
        match operation {
            SelectionOperation::Replace => self.selected = matched,
            SelectionOperation::Add => self.selected.extend(matched),
            SelectionOperation::Toggle => {
                for item in matched {
                    if !self.selected.remove(&item) {
                        self.selected.insert(item);
                    }
                }
            }
            SelectionOperation::Remove => {
                for item in matched {
                    self.selected.remove(&item);
                }
            }
        }
        Ok(SceneSelectionUpdate {
            hit: None,
            selected: self.selected.clone(),
            revision,
            changed: revision_changed || before != self.selected,
        })
    }

    /// Clear the selection and bind the empty result to a canonical revision.
    pub fn clear_for_revision(&mut self, revision: u64) -> SceneSelectionUpdate<K> {
        let changed = self.revision != Some(revision) || !self.selected.is_empty();
        self.selected.clear();
        self.revision = Some(revision);
        SceneSelectionUpdate {
            hit: None,
            selected: BTreeSet::new(),
            revision,
            changed,
        }
    }

    pub fn invalidate(&mut self) {
        self.selected.clear();
        self.revision = None;
    }
}

fn marquee_matches(marquee: SceneRect, bounds: SceneRect, matching: MarqueeMatch) -> bool {
    match matching {
        MarqueeMatch::Intersects => {
            marquee.x < bounds.x + bounds.width
                && bounds.x < marquee.x + marquee.width
                && marquee.y < bounds.y + bounds.height
                && bounds.y < marquee.y + marquee.height
        }
        MarqueeMatch::FullyContains => {
            bounds.x >= marquee.x
                && bounds.y >= marquee.y
                && bounds.x + bounds.width <= marquee.x + marquee.width
                && bounds.y + bounds.height <= marquee.y + marquee.height
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Affine2, SceneNode, SceneRect};
    use doofusdock_core::PanelId;
    use std::collections::BTreeMap;

    fn transformed_frame(revision: u64, generation: u64) -> SceneFrame {
        let panel = PanelId("content".into());
        let mut transforms = BTreeMap::new();
        transforms.insert(panel, Affine2::new(2.0, 0.0, 0.0, 2.0, 40.0, 30.0).unwrap());
        SceneFrame::build(
            &SceneNode::panel(
                "content",
                SceneRect {
                    x: 0.0,
                    y: 0.0,
                    width: 100.0,
                    height: 80.0,
                },
            ),
            revision,
            generation,
        )
        .unwrap()
        .with_panel_transforms(&transforms, revision, generation)
        .unwrap()
    }

    fn resolve_item(hit: &SceneHit) -> Option<&'static str> {
        if hit.panel.0 != "content" {
            return None;
        }
        if hit.local_point.x < 50.0 {
            Some("item-left")
        } else {
            Some("item-right")
        }
    }

    fn marquee_request(
        bounds: SceneRect,
        revision: u64,
        generation: u64,
        operation: SelectionOperation,
        matching: MarqueeMatch,
    ) -> SceneMarqueeRequest {
        SceneMarqueeRequest {
            bounds,
            revision,
            generation,
            operation,
            matching,
        }
    }

    #[test]
    fn transformed_scene_selection_supports_replace_add_toggle_and_remove() {
        let frame = transformed_frame(7, 11);
        let mut selection = SceneSelectionModel::<String>::default();
        let update = selection
            .apply_at(
                &frame,
                ScenePoint { x: 64.0, y: 58.0 },
                7,
                11,
                SelectionOperation::Replace,
                |hit| resolve_item(hit).map(str::to_owned),
            )
            .unwrap();
        assert_eq!(
            update.hit.unwrap().local_point,
            ScenePoint { x: 12.0, y: 14.0 }
        );
        assert_eq!(update.selected, BTreeSet::from(["item-left".to_owned()]));

        let update = selection
            .apply_at(
                &frame,
                ScenePoint { x: 180.0, y: 50.0 },
                7,
                11,
                SelectionOperation::Add,
                |hit| resolve_item(hit).map(str::to_owned),
            )
            .unwrap();
        assert_eq!(update.selected.len(), 2);
        selection
            .apply_at(
                &frame,
                ScenePoint { x: 64.0, y: 58.0 },
                7,
                11,
                SelectionOperation::Toggle,
                |hit| resolve_item(hit).map(str::to_owned),
            )
            .unwrap();
        assert_eq!(
            selection.selected(),
            &BTreeSet::from(["item-right".to_owned()])
        );
        selection
            .apply_at(
                &frame,
                ScenePoint { x: 180.0, y: 50.0 },
                7,
                11,
                SelectionOperation::Remove,
                |hit| resolve_item(hit).map(str::to_owned),
            )
            .unwrap();
        assert!(selection.selected().is_empty());
    }

    #[test]
    fn selection_accepts_revision_bound_hits_from_the_scene_pointer_router() {
        let frame = transformed_frame(12, 5);
        let mut router = crate::ScenePointerRouter::default();
        let dispatch = router
            .route(
                &frame,
                crate::ScenePointerPhase::Press,
                ScenePoint { x: 64.0, y: 58.0 },
                12,
                5,
            )
            .unwrap();
        let mut selection = SceneSelectionModel::<String>::default();
        let update = selection.apply_hit(dispatch.target, 12, SelectionOperation::Replace, |hit| {
            resolve_item(hit).map(str::to_owned)
        });
        assert_eq!(update.selected, BTreeSet::from(["item-left".to_owned()]));
        assert_eq!(
            update.hit.unwrap().local_point,
            ScenePoint { x: 12.0, y: 14.0 }
        );
    }

    #[test]
    fn scene_selection_clears_on_revision_change_and_rejects_stale_coordinates() {
        let frame = transformed_frame(7, 11);
        let mut selection = SceneSelectionModel::<String>::default();
        selection
            .apply_at(
                &frame,
                ScenePoint { x: 64.0, y: 58.0 },
                7,
                11,
                SelectionOperation::Replace,
                |hit| resolve_item(hit).map(str::to_owned),
            )
            .unwrap();
        assert!(selection.selected_for_revision(7).is_some());
        assert!(selection.selected_for_revision(8).is_none());
        assert!(
            selection
                .apply_at(
                    &frame,
                    ScenePoint { x: 64.0, y: 58.0 },
                    8,
                    11,
                    SelectionOperation::Add,
                    |hit| resolve_item(hit).map(str::to_owned),
                )
                .is_err()
        );
        assert_eq!(
            selection.selected(),
            &BTreeSet::from(["item-left".to_owned()])
        );

        let next = transformed_frame(8, 12);
        let update = selection
            .apply_at(
                &next,
                ScenePoint { x: 180.0, y: 50.0 },
                8,
                12,
                SelectionOperation::Add,
                |hit| resolve_item(hit).map(str::to_owned),
            )
            .unwrap();
        assert!(update.changed);
        assert_eq!(update.selected, BTreeSet::from(["item-right".to_owned()]));
        assert!(selection.clear_for_revision(9).changed);
        assert!(selection.selected().is_empty());
    }

    #[test]
    fn marquee_selection_supports_intersection_containment_and_all_operations() {
        let frame = transformed_frame(21, 4);
        let mut selection = SceneSelectionModel::<String>::default();
        let items = vec![
            (
                "inside".to_owned(),
                SceneRect {
                    x: 45.0,
                    y: 35.0,
                    width: 10.0,
                    height: 10.0,
                },
            ),
            (
                "crossing".to_owned(),
                SceneRect {
                    x: 58.0,
                    y: 40.0,
                    width: 16.0,
                    height: 16.0,
                },
            ),
            (
                "outside".to_owned(),
                SceneRect {
                    x: 80.0,
                    y: 80.0,
                    width: 10.0,
                    height: 10.0,
                },
            ),
        ];
        let marquee = SceneRect {
            x: 40.0,
            y: 30.0,
            width: 25.0,
            height: 25.0,
        };
        let update = selection
            .apply_marquee(
                &frame,
                marquee_request(
                    marquee,
                    21,
                    4,
                    SelectionOperation::Replace,
                    MarqueeMatch::Intersects,
                ),
                items.clone(),
            )
            .unwrap();
        assert_eq!(
            update.selected,
            BTreeSet::from(["crossing".to_owned(), "inside".to_owned()])
        );
        let update = selection
            .apply_marquee(
                &frame,
                marquee_request(
                    marquee,
                    21,
                    4,
                    SelectionOperation::Replace,
                    MarqueeMatch::FullyContains,
                ),
                items.clone(),
            )
            .unwrap();
        assert_eq!(update.selected, BTreeSet::from(["inside".to_owned()]));
        let update = selection
            .apply_marquee(
                &frame,
                marquee_request(
                    marquee,
                    21,
                    4,
                    SelectionOperation::Add,
                    MarqueeMatch::Intersects,
                ),
                items.clone(),
            )
            .unwrap();
        assert_eq!(update.selected.len(), 2);
        let update = selection
            .apply_marquee(
                &frame,
                marquee_request(
                    marquee,
                    21,
                    4,
                    SelectionOperation::Toggle,
                    MarqueeMatch::Intersects,
                ),
                items.clone(),
            )
            .unwrap();
        assert!(update.selected.is_empty());
        let update = selection
            .apply_marquee(
                &frame,
                marquee_request(
                    marquee,
                    21,
                    4,
                    SelectionOperation::Add,
                    MarqueeMatch::Intersects,
                ),
                items,
            )
            .unwrap();
        assert_eq!(update.selected.len(), 2);
        let update = selection
            .apply_marquee(
                &frame,
                marquee_request(
                    marquee,
                    21,
                    4,
                    SelectionOperation::Remove,
                    MarqueeMatch::Intersects,
                ),
                vec![(
                    "crossing".to_owned(),
                    SceneRect {
                        x: 58.0,
                        y: 40.0,
                        width: 16.0,
                        height: 16.0,
                    },
                )],
            )
            .unwrap();
        assert_eq!(update.selected, BTreeSet::from(["inside".to_owned()]));
    }

    #[test]
    fn invalid_or_stale_marquee_does_not_partially_mutate_selection() {
        let frame = transformed_frame(21, 4);
        let mut selection = SceneSelectionModel::<String>::default();
        selection
            .apply_marquee(
                &frame,
                marquee_request(
                    SceneRect {
                        x: 40.0,
                        y: 30.0,
                        width: 25.0,
                        height: 25.0,
                    },
                    21,
                    4,
                    SelectionOperation::Replace,
                    MarqueeMatch::Intersects,
                ),
                vec![(
                    "kept".to_owned(),
                    SceneRect {
                        x: 42.0,
                        y: 32.0,
                        width: 5.0,
                        height: 5.0,
                    },
                )],
            )
            .unwrap();
        let before = selection.selected().clone();
        assert!(
            selection
                .apply_marquee(
                    &frame,
                    marquee_request(
                        SceneRect {
                            x: 40.0,
                            y: 30.0,
                            width: 25.0,
                            height: 25.0
                        },
                        21,
                        4,
                        SelectionOperation::Replace,
                        MarqueeMatch::Intersects,
                    ),
                    vec![
                        (
                            "would-match".to_owned(),
                            SceneRect {
                                x: 42.0,
                                y: 32.0,
                                width: 5.0,
                                height: 5.0
                            }
                        ),
                        (
                            "invalid".to_owned(),
                            SceneRect {
                                x: 1.0,
                                y: 1.0,
                                width: f64::NAN,
                                height: 2.0
                            }
                        ),
                    ],
                )
                .is_err()
        );
        assert_eq!(selection.selected(), &before);
        assert!(
            selection
                .apply_marquee(
                    &frame,
                    marquee_request(
                        SceneRect {
                            x: 40.0,
                            y: 30.0,
                            width: 25.0,
                            height: 25.0
                        },
                        22,
                        4,
                        SelectionOperation::Replace,
                        MarqueeMatch::Intersects,
                    ),
                    Vec::<(String, SceneRect)>::new(),
                )
                .is_err()
        );
        assert_eq!(selection.selected(), &before);
    }
}
