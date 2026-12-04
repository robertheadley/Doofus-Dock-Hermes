//! Conservative syntax-only import candidates for the Code Graph.

use proc_macro2::LineColumn;
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    Item, UseTree,
    visit::{self, Visit},
};

const MAX_SHADOW_WALK: usize = 64;

#[derive(Debug)]
pub(crate) struct Binding {
    pub alias: String,
    pub written_path: String,
    pub declaration: LineColumn,
    supported: bool,
}

#[derive(Default)]
struct ModuleScope {
    bindings: BTreeMap<String, Vec<Binding>>,
    declarations: BTreeSet<String>,
    glob: bool,
    duplicate: bool,
}

#[derive(Default)]
struct Shadow {
    names: BTreeSet<String>,
    opaque: bool,
    depth: usize,
}

impl<'ast> Visit<'ast> for Shadow {
    fn visit_pat_ident(&mut self, pattern: &'ast syn::PatIdent) {
        self.names.insert(pattern.ident.to_string());
        visit::visit_pat_ident(self, pattern);
    }

    fn visit_expr(&mut self, expression: &'ast syn::Expr) {
        if self.depth == MAX_SHADOW_WALK {
            self.opaque = true;
            return;
        }
        self.depth += 1;
        visit::visit_expr(self, expression);
        self.depth -= 1;
    }

    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        if matches!(stmt, syn::Stmt::Item(_) | syn::Stmt::Macro(_)) {
            // A block-local item/import or a statement macro can introduce
            // names. Avoid deciding its visibility from written order.
            self.opaque = true;
            return;
        }
        visit::visit_stmt(self, stmt);
    }
}

#[derive(Default)]
pub(crate) struct Imports {
    modules: BTreeMap<String, ModuleScope>,
    functions: BTreeMap<LineColumn, Shadow>,
}

fn scoped(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.into()
    } else {
        format!("{module}::{name}")
    }
}

fn uncertain(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .any(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr"))
}

fn flatten(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    scope: &mut ModuleScope,
    declaration: LineColumn,
    supported: bool,
) {
    let leaf = match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            flatten(&path.tree, prefix, scope, declaration, supported);
            prefix.pop();
            return;
        }
        UseTree::Group(group) => {
            for tree in &group.items {
                flatten(tree, prefix, scope, declaration, supported);
            }
            return;
        }
        UseTree::Glob(_) => {
            scope.glob = true;
            return;
        }
        UseTree::Name(name) => (name.ident.to_string(), None),
        UseTree::Rename(rename) => (rename.ident.to_string(), Some(rename.rename.to_string())),
    };
    let (ident, rename) = leaf;
    let namespace_self = ident == "self";
    let alias = match (rename, namespace_self) {
        (Some(alias), _) => alias,
        (None, true) => match prefix.last() {
            Some(name) => name.clone(),
            None => return,
        },
        (None, false) => ident.clone(),
    };
    if alias == "_" || (namespace_self && prefix.is_empty()) {
        return;
    }
    let mut target = prefix.clone();
    if !namespace_self {
        target.push(ident);
    }
    let rooted = target
        .first()
        .is_some_and(|first| matches!(first.as_str(), "crate" | "self" | "super"));
    scope
        .bindings
        .entry(alias.clone())
        .or_default()
        .push(Binding {
            alias,
            written_path: target.join("::"),
            declaration,
            supported: supported && rooted && target.len() > 1,
        });
}

fn declared_name(item: &Item) -> Option<&syn::Ident> {
    match item {
        Item::Const(item) => Some(&item.ident),
        Item::Enum(item) => Some(&item.ident),
        Item::ExternCrate(item) => Some(item.rename.as_ref().map_or(&item.ident, |(_, name)| name)),
        Item::Fn(item) => Some(&item.sig.ident),
        Item::Mod(item) => Some(&item.ident),
        Item::Static(item) => Some(&item.ident),
        Item::Struct(item) => Some(&item.ident),
        Item::Trait(item) => Some(&item.ident),
        Item::TraitAlias(item) => Some(&item.ident),
        Item::Type(item) => Some(&item.ident),
        Item::Union(item) => Some(&item.ident),
        _ => None,
    }
}

fn visit_module(items: &[Item], module: &str, conditional: bool, imports: &mut Imports) {
    let mut scope = ModuleScope::default();
    for item in items {
        if let Some(name) = declared_name(item) {
            scope.declarations.insert(name.to_string());
        }
        match item {
            Item::Use(item) => flatten(
                &item.tree,
                &mut Vec::new(),
                &mut scope,
                item.use_token.span.start(),
                item.leading_colon.is_none() && !conditional && !uncertain(&item.attrs),
            ),
            Item::Mod(item) => {
                if let Some((_, items)) = &item.content {
                    visit_module(
                        items,
                        &scoped(module, &item.ident.to_string()),
                        conditional || uncertain(&item.attrs),
                        imports,
                    );
                }
            }
            Item::Fn(item) => {
                let mut shadow = Shadow::default();
                for arg in &item.sig.inputs {
                    shadow.visit_fn_arg(arg);
                }
                for param in &item.sig.generics.params {
                    match param {
                        syn::GenericParam::Type(param) => {
                            shadow.names.insert(param.ident.to_string());
                        }
                        syn::GenericParam::Const(param) => {
                            shadow.names.insert(param.ident.to_string());
                        }
                        syn::GenericParam::Lifetime(_) => {}
                    }
                }
                shadow.visit_block(&item.block);
                imports
                    .functions
                    .insert(item.sig.ident.span().start(), shadow);
            }
            _ => {}
        }
    }
    imports
        .modules
        .entry(module.into())
        .and_modify(|prior| prior.duplicate = true)
        .or_insert(scope);
}

impl Imports {
    pub(crate) fn from_parsed(file: &syn::File) -> Self {
        let mut result = Self::default();
        visit_module(&file.items, "", uncertain(&file.attrs), &mut result);
        result
    }

    pub(crate) fn candidate(
        &self,
        local_module: &str,
        caller: LineColumn,
        alias: &str,
    ) -> Result<Option<&Binding>, &'static str> {
        let Some(scope) = self.modules.get(local_module) else {
            return Ok(None);
        };
        let Some(bindings) = scope.bindings.get(alias) else {
            return Ok(None);
        };
        let Some(shadow) = self.functions.get(&caller) else {
            return Ok(None);
        };
        if shadow.names.contains(alias) {
            return Err("shadowed_import_binding");
        }
        if shadow.opaque {
            return Err("local_scope_not_analyzed");
        }
        if scope.glob
            || scope.duplicate
            || scope.declarations.contains(alias)
            || bindings.len() != 1
        {
            return Err("ambiguous_import_binding");
        }
        let binding = &bindings[0];
        if !binding.supported {
            return Err("unsupported_import_binding");
        }
        Ok(Some(binding))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handles_groups_self_aliases_and_conservative_function_guards() {
        let file = crate::context_rust_symbols::parse(
            r#"
           use crate::storage::{self as disk, load as open};
           fn clean() { open(); disk::read(); }
           fn shadow(open: fn()) { open(); }
           fn local_use() { use other::open; open(); }
           #[cfg(test)] use crate::test_only as conditional;
        "#,
        )
        .unwrap();
        let index = Imports::from_parsed(&file);
        let start = |line| {
            *index
                .functions
                .keys()
                .find(|position| position.line == line)
                .unwrap()
        };
        assert_eq!(
            index
                .candidate("", start(3), "disk")
                .unwrap()
                .unwrap()
                .written_path,
            "crate::storage"
        );
        assert_eq!(
            index
                .candidate("", start(3), "open")
                .unwrap()
                .unwrap()
                .written_path,
            "crate::storage::load"
        );
        assert_eq!(
            index.candidate("", start(4), "open").unwrap_err(),
            "shadowed_import_binding"
        );
        assert_eq!(
            index.candidate("", start(5), "open").unwrap_err(),
            "local_scope_not_analyzed"
        );
        assert_eq!(
            index.candidate("", start(3), "conditional").unwrap_err(),
            "unsupported_import_binding"
        );
    }
}
