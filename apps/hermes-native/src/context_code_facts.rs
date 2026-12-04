//! Shared syntax facts used by committed-source language adapters.

use proc_macro2::LineColumn;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Language {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Tsx,
}

impl Language {
    pub(crate) fn for_path(path: &str) -> Option<Self> {
        match path.rsplit_once('.')?.1 {
            "rs" => Some(Self::Rust),
            "py" => Some(Self::Python),
            "js" | "cjs" | "mjs" | "jsx" => Some(Self::JavaScript),
            "ts" | "mts" | "cts" => Some(Self::TypeScript),
            "tsx" => Some(Self::Tsx),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Python => "python",
            Self::JavaScript => "javascript",
            Self::TypeScript | Self::Tsx => "typescript",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SymbolKind {
    Function,
    Method,
    Struct,
    Enum,
    EnumVariant,
    Union,
    Trait,
    TypeAlias,
    AssociatedType,
    Constant,
    AssociatedConstant,
    Static,
    Module,
    Macro,
}

#[derive(Debug, Serialize)]
pub(crate) struct Symbol {
    pub name: String,
    pub qualified_name: String,
    pub kind: SymbolKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declared_trait: Option<String>,
    #[serde(skip)]
    pub start: LineColumn,
    #[serde(skip)]
    pub region: Option<(LineColumn, LineColumn)>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Dispatch {
    WrittenPath,
    QualifiedPath,
    MethodSyntax,
    PythonLocalName,
    PythonPossibleShadow,
    PythonAttribute,
    ScriptLocalName,
    ScriptPossibleShadow,
    ScriptMember,
}

#[derive(Debug, Serialize)]
pub(crate) struct CallSite {
    pub name: String,
    pub written_path: String,
    pub enclosing_function: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enclosing_impl_trait: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written_self_type: Option<String>,
    pub dispatch: Dispatch,
    #[serde(skip)]
    pub start: LineColumn,
    #[serde(skip)]
    pub free_function_start: Option<LineColumn>,
}

impl CallSite {
    pub(crate) fn is_written_path(&self) -> bool {
        matches!(self.dispatch, Dispatch::WrittenPath)
    }
}

#[derive(Debug)]
pub(crate) struct NamedImport {
    pub local: String,
    pub imported: String,
    pub specifier: String,
    pub declaration: LineColumn,
    pub target: Option<String>,
}

#[derive(Default)]
pub(crate) struct ModuleFacts {
    pub exports: BTreeSet<String>,
    pub imports: BTreeMap<String, NamedImport>,
}
