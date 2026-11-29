//! Bounded metadata catalog for host-managed canonical workspace documents.
//!
//! The catalog stores workspace identity and lifecycle only. Each workspace's
//! `LayoutDocument` remains the sole authority for panel ownership and layout.
use crate::{
    DockError, DockResult, ErrorCode, LayoutDocument, WorkspaceId, WorkspacePreferencesStore,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MAX_WORKSPACES: usize = 256;
pub(super) const MAX_WORKSPACE_ID_BYTES: usize = 128;
pub(super) const MAX_WORKSPACE_TITLE_BYTES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceInfo {
    pub id: WorkspaceId,
    pub title: String,
    #[serde(default)]
    pub archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_source: Option<WorkspaceId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceCatalog {
    #[serde(default = "current_workspace_catalog_schema")]
    pub schema_version: u32,
    pub active: Option<WorkspaceId>,
    /// Stable display order for both active and archived workspaces.
    pub order: Vec<WorkspaceId>,
    pub workspaces: BTreeMap<WorkspaceId, WorkspaceInfo>,
}

pub(super) fn current_workspace_catalog_schema() -> u32 {
    1
}

impl Default for WorkspaceCatalog {
    fn default() -> Self {
        Self {
            schema_version: 1,
            active: None,
            order: Vec::new(),
            workspaces: BTreeMap::new(),
        }
    }
}

impl WorkspaceCatalog {
    pub const CURRENT_SCHEMA: u32 = 1;

    pub fn validate(&self) -> DockResult<()> {
        if self.schema_version != Self::CURRENT_SCHEMA || self.workspaces.len() > MAX_WORKSPACES {
            return Err(workspace_error(
                if self.workspaces.len() > MAX_WORKSPACES {
                    ErrorCode::ResourceLimit
                } else {
                    ErrorCode::SchemaError
                },
                "Workspace catalog schema or size is unsupported.",
                format!(
                    "schema={}:count={}",
                    self.schema_version,
                    self.workspaces.len()
                ),
            ));
        }
        if self.order.len() != self.workspaces.len() {
            return Err(workspace_error(
                ErrorCode::SchemaError,
                "Workspace order must contain every catalog entry exactly once.",
                format!(
                    "order={}:entries={}",
                    self.order.len(),
                    self.workspaces.len()
                ),
            ));
        }
        let mut ordered = BTreeSet::new();
        for id in &self.order {
            if !ordered.insert(id) || !self.workspaces.contains_key(id) {
                return Err(workspace_error(
                    ErrorCode::SchemaError,
                    "Workspace order contains a duplicate or unknown ID.",
                    &id.0,
                ));
            }
        }
        for (id, info) in &self.workspaces {
            validate_id(id)?;
            validate_title(&info.title)?;
            if id != &info.id {
                return Err(workspace_error(
                    ErrorCode::SchemaError,
                    "Workspace catalog key does not match its entry ID.",
                    &id.0,
                ));
            }
            if let Some(source) = &info.template_source
                && (source == id || !self.workspaces.contains_key(source))
            {
                return Err(workspace_error(
                    ErrorCode::NotFound,
                    "Workspace template source does not exist.",
                    &source.0,
                ));
            }
        }
        if let Some(active) = &self.active
            && self
                .workspaces
                .get(active)
                .is_none_or(|workspace| workspace.archived)
        {
            return Err(workspace_error(
                ErrorCode::SchemaError,
                "Active workspace must reference a non-archived entry.",
                &active.0,
            ));
        }
        Ok(())
    }

    pub fn create(&mut self, id: WorkspaceId, title: impl Into<String>) -> DockResult<()> {
        self.mutate(|catalog| {
            catalog.insert(WorkspaceInfo {
                id,
                title: title.into(),
                archived: false,
                template_source: None,
            })
        })
    }

    /// Add a new workspace catalog entry tied to a layout-template source.
    /// The host instantiates the source document under the new workspace ID.
    pub fn duplicate_layout_template(
        &mut self,
        source: &WorkspaceId,
        id: WorkspaceId,
        title: impl Into<String>,
    ) -> DockResult<()> {
        self.mutate(|catalog| {
            if !catalog.workspaces.contains_key(source) {
                return Err(workspace_error(
                    ErrorCode::NotFound,
                    "Workspace template source does not exist.",
                    &source.0,
                ));
            }
            catalog.insert(WorkspaceInfo {
                id,
                title: title.into(),
                archived: false,
                template_source: Some(source.clone()),
            })
        })
    }

    pub fn rename(&mut self, id: &WorkspaceId, title: impl Into<String>) -> DockResult<()> {
        let title = title.into();
        self.mutate(|catalog| {
            validate_title(&title)?;
            let workspace = catalog.workspaces.get_mut(id).ok_or_else(|| {
                workspace_error(ErrorCode::NotFound, "Workspace was not found.", &id.0)
            })?;
            workspace.title = title;
            Ok(())
        })
    }

    pub fn activate(&mut self, id: &WorkspaceId) -> DockResult<bool> {
        let changed = self.active.as_ref() != Some(id);
        self.mutate(|catalog| {
            let workspace = catalog.workspaces.get(id).ok_or_else(|| {
                workspace_error(ErrorCode::NotFound, "Workspace was not found.", &id.0)
            })?;
            if workspace.archived {
                return Err(workspace_error(
                    ErrorCode::ConstraintViolation,
                    "An archived workspace cannot be activated.",
                    &id.0,
                ));
            }
            catalog.active = Some(id.clone());
            Ok(())
        })?;
        Ok(changed)
    }

    pub fn reorder(&mut self, id: &WorkspaceId, index: usize) -> DockResult<bool> {
        let old = self.order.iter().position(|candidate| candidate == id);
        let changed = old.is_some_and(|old| old != index);
        self.mutate(|catalog| {
            let old = catalog
                .order
                .iter()
                .position(|candidate| candidate == id)
                .ok_or_else(|| {
                    workspace_error(ErrorCode::NotFound, "Workspace was not found.", &id.0)
                })?;
            if index >= catalog.order.len() {
                return Err(workspace_error(
                    ErrorCode::InvalidLayout,
                    "Workspace order index is out of bounds.",
                    index.to_string(),
                ));
            }
            let entry = catalog.order.remove(old);
            catalog.order.insert(index, entry);
            Ok(())
        })?;
        Ok(changed)
    }

    pub fn archive(&mut self, id: &WorkspaceId) -> DockResult<()> {
        self.mutate(|catalog| {
            let workspace = catalog.workspaces.get_mut(id).ok_or_else(|| {
                workspace_error(ErrorCode::NotFound, "Workspace was not found.", &id.0)
            })?;
            if workspace.archived {
                return Ok(());
            }
            if catalog.active.as_ref() == Some(id) {
                let replacement = catalog.order.iter().find(|candidate| {
                    *candidate != id
                        && catalog
                            .workspaces
                            .get(*candidate)
                            .is_some_and(|entry| !entry.archived)
                });
                let Some(replacement) = replacement.cloned() else {
                    return Err(workspace_error(
                        ErrorCode::ConstraintViolation,
                        "The last active workspace cannot be archived.",
                        &id.0,
                    ));
                };
                catalog.active = Some(replacement);
            }
            catalog.workspaces.get_mut(id).unwrap().archived = true;
            Ok(())
        })
    }

    pub fn restore(&mut self, id: &WorkspaceId) -> DockResult<bool> {
        let was_archived = self.workspaces.get(id).is_some_and(|entry| entry.archived);
        self.mutate(|catalog| {
            let workspace = catalog.workspaces.get_mut(id).ok_or_else(|| {
                workspace_error(ErrorCode::NotFound, "Workspace was not found.", &id.0)
            })?;
            workspace.archived = false;
            Ok(())
        })?;
        Ok(was_archived)
    }

    /// Remove only when the owning canonical document has no retained content.
    pub fn delete(&mut self, id: &WorkspaceId, document: &LayoutDocument) -> DockResult<()> {
        self.mutate(|catalog| {
            if catalog.active.as_ref() == Some(id) {
                return Err(workspace_error(
                    ErrorCode::ConstraintViolation,
                    "The active workspace cannot be deleted.",
                    &id.0,
                ));
            }
            if &document.workspace != id
                || document.root.is_some()
                || !document.floating_windows.is_empty()
                || !document.auto_hide_panels.is_empty()
                || !document.closed_panels.is_empty()
                || !document.panels.is_empty()
            {
                return Err(workspace_error(
                    ErrorCode::ConstraintViolation,
                    "Workspace deletion requires its matching empty canonical document.",
                    &id.0,
                ));
            }
            if catalog.workspaces.remove(id).is_none() {
                return Err(workspace_error(
                    ErrorCode::NotFound,
                    "Workspace was not found.",
                    &id.0,
                ));
            }
            catalog.order.retain(|candidate| candidate != id);
            for entry in catalog.workspaces.values_mut() {
                if entry.template_source.as_ref() == Some(id) {
                    entry.template_source = None;
                }
            }
            Ok(())
        })
    }

    pub fn to_json(&self) -> DockResult<String> {
        self.validate()?;
        serde_json::to_string_pretty(self).map_err(|error| {
            workspace_error(
                ErrorCode::SerializationError,
                "Workspace catalog encoding failed.",
                error.to_string(),
            )
        })
    }

    pub fn from_json(json: &str, maximum_bytes: usize) -> DockResult<Self> {
        if json.len() > maximum_bytes {
            return Err(workspace_error(
                ErrorCode::ResourceLimit,
                "Workspace catalog exceeds its byte limit.",
                json.len().to_string(),
            ));
        }
        let catalog: Self = serde_json::from_str(json).map_err(|error| {
            workspace_error(
                ErrorCode::SerializationError,
                "Workspace catalog decoding failed.",
                error.to_string(),
            )
        })?;
        catalog.validate()?;
        Ok(catalog)
    }

    fn insert(&mut self, info: WorkspaceInfo) -> DockResult<()> {
        validate_id(&info.id)?;
        validate_title(&info.title)?;
        if self.workspaces.len() >= MAX_WORKSPACES {
            return Err(workspace_error(
                ErrorCode::ResourceLimit,
                "Workspace catalog has reached its entry limit.",
                self.workspaces.len().to_string(),
            ));
        }
        if self.workspaces.contains_key(&info.id) {
            return Err(workspace_error(
                ErrorCode::DuplicateId,
                "Workspace ID already exists.",
                &info.id.0,
            ));
        }
        self.order.push(info.id.clone());
        self.workspaces.insert(info.id.clone(), info);
        if self.active.is_none() {
            self.active = self.order.first().cloned();
        }
        Ok(())
    }

    fn mutate(&mut self, action: impl FnOnce(&mut Self) -> DockResult<()>) -> DockResult<()> {
        let mut candidate = self.clone();
        action(&mut candidate)?;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }
}

pub fn save_workspace_catalog(
    store: &WorkspacePreferencesStore,
    owner: &WorkspaceId,
    catalog: &WorkspaceCatalog,
) -> DockResult<()> {
    catalog.validate()?;
    let value = serde_json::to_value(catalog).map_err(|error| {
        workspace_error(
            ErrorCode::SerializationError,
            "Workspace catalog encoding failed.",
            error.to_string(),
        )
    })?;
    store.save(owner, &value)
}

pub fn load_workspace_catalog(
    store: &WorkspacePreferencesStore,
    owner: &WorkspaceId,
    maximum_bytes: usize,
) -> DockResult<WorkspaceCatalog> {
    let value: Value = store.load(owner)?;
    decode_workspace_catalog(value, maximum_bytes)
}

pub fn recover_workspace_catalog(
    store: &WorkspacePreferencesStore,
    owner: &WorkspaceId,
    maximum_bytes: usize,
) -> DockResult<WorkspaceCatalog> {
    let value: Value = store.recover(owner)?;
    decode_workspace_catalog(value, maximum_bytes)
}

pub(super) fn decode_workspace_catalog(
    value: Value,
    maximum_bytes: usize,
) -> DockResult<WorkspaceCatalog> {
    let json = serde_json::to_string(&value).map_err(|error| {
        workspace_error(
            ErrorCode::SerializationError,
            "Workspace catalog decoding failed.",
            error.to_string(),
        )
    })?;
    WorkspaceCatalog::from_json(&json, maximum_bytes)
}

pub(super) fn validate_id(id: &WorkspaceId) -> DockResult<()> {
    if id.0.is_empty()
        || id.0.len() > MAX_WORKSPACE_ID_BYTES
        || !id
            .0
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
    {
        return Err(workspace_error(
            ErrorCode::InvalidId,
            "Workspace ID is invalid or unbounded.",
            &id.0,
        ));
    }
    Ok(())
}

pub(super) fn validate_title(title: &str) -> DockResult<()> {
    if title.trim().is_empty()
        || title.len() > MAX_WORKSPACE_TITLE_BYTES
        || title.chars().any(char::is_control)
    {
        return Err(workspace_error(
            ErrorCode::InvalidLayout,
            "Workspace title is invalid or unbounded.",
            title,
        ));
    }
    Ok(())
}

pub(super) fn workspace_error(
    code: ErrorCode,
    message: &str,
    context: impl Into<String>,
) -> DockError {
    DockError::new(code, message, context)
}
