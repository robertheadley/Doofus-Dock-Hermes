//! Rust call expressions as written, not a resolved runtime call graph.

use crate::context_rust_symbols::{parse, path_name};
use proc_macro2::LineColumn;
use serde::Serialize;
use syn::{
    Expr, Ident, Type,
    visit::{self, Visit},
};

const MAX_EXPR_NESTING: usize = 96;

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Dispatch {
    WrittenPath,
    QualifiedPath,
    MethodSyntax,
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
    dispatch: Dispatch,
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

struct FunctionScope {
    name: String,
    trait_name: Option<String>,
    free_start: Option<LineColumn>,
}

#[derive(Default)]
struct Collector {
    scope: Vec<String>,
    enclosing: Option<FunctionScope>,
    impl_trait: Option<String>,
    expr_depth: usize,
    exceeded_depth: bool,
    calls: Vec<CallSite>,
}

impl Collector {
    fn in_scope(&mut self, name: String, visit: impl FnOnce(&mut Self)) {
        self.scope.push(name);
        visit(self);
        self.scope.pop();
    }

    fn in_function(
        &mut self,
        name: &Ident,
        trait_name: Option<String>,
        block: &syn::Block,
        free: bool,
    ) {
        self.in_scope(name.to_string(), |visitor| {
            let parent = visitor.enclosing.replace(FunctionScope {
                name: visitor.scope.join("::"),
                trait_name,
                free_start: free.then(|| name.span().start()),
            });
            visitor.visit_block(block);
            visitor.enclosing = parent;
        });
    }

    fn record(
        &mut self,
        name: &Ident,
        written_path: String,
        dispatch: Dispatch,
        written_self_type: Option<String>,
    ) {
        self.calls.push(CallSite {
            name: name.to_string(),
            written_path,
            enclosing_function: self.enclosing.as_ref().map(|scope| scope.name.clone()),
            enclosing_impl_trait: self
                .enclosing
                .as_ref()
                .and_then(|scope| scope.trait_name.clone()),
            written_self_type,
            dispatch,
            start: name.span().start(),
            free_function_start: self.enclosing.as_ref().and_then(|scope| scope.free_start),
        });
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        self.in_scope(item.ident.to_string(), |visitor| {
            visit::visit_item_mod(visitor, item)
        });
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        let owner = match item.self_ty.as_ref() {
            Type::Path(path) if path.qself.is_none() => path_name(&path.path),
            _ => "<impl>".into(),
        };
        let parent_trait = std::mem::replace(
            &mut self.impl_trait,
            item.trait_.as_ref().map(|(_, path, _)| path_name(path)),
        );
        self.in_scope(owner, |visitor| visit::visit_item_impl(visitor, item));
        self.impl_trait = parent_trait;
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        self.in_scope(item.ident.to_string(), |visitor| {
            visit::visit_item_trait(visitor, item)
        });
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.in_function(&item.sig.ident, None, &item.block, true);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.in_function(&item.sig.ident, self.impl_trait.clone(), &item.block, false);
    }

    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        if let Some(block) = &item.default {
            self.in_function(&item.sig.ident, None, block, false);
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        if self.expr_depth == MAX_EXPR_NESTING {
            self.exceeded_depth = true;
            return;
        }
        self.expr_depth += 1;
        visit::visit_expr(self, expr);
        self.expr_depth -= 1;
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        let mut callee = call.func.as_ref();
        loop {
            match callee {
                Expr::Paren(expr) => callee = &expr.expr,
                Expr::Group(expr) => callee = &expr.expr,
                _ => break,
            }
        }
        if let Expr::Path(path) = callee
            && let Some(last) = path.path.segments.last()
        {
            let mut written_path = path_name(&path.path);
            if path.path.leading_colon.is_some() {
                written_path.insert_str(0, "::");
            }
            let dispatch = if path.qself.is_some() {
                Dispatch::QualifiedPath
            } else {
                Dispatch::WrittenPath
            };
            let written_self_type = path
                .qself
                .as_ref()
                .and_then(|qself| match qself.ty.as_ref() {
                    Type::Path(path) if path.qself.is_none() => Some(path_name(&path.path)),
                    _ => None,
                });
            self.record(&last.ident, written_path, dispatch, written_self_type);
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        self.record(
            &call.method,
            call.method.to_string(),
            Dispatch::MethodSyntax,
            None,
        );
        visit::visit_expr_method_call(self, call);
    }
}

pub(crate) fn extract(source: &str) -> Result<Vec<CallSite>, ()> {
    from_parsed(&parse(source)?)
}

pub(crate) fn from_parsed(file: &syn::File) -> Result<Vec<CallSite>, ()> {
    let mut collector = Collector::default();
    collector.visit_file(file);
    if collector.exceeded_depth {
        return Err(());
    }
    collector.calls.sort_by_key(|call| call.start);
    Ok(collector.calls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_written_calls_without_claiming_target_resolution() {
        let source = r#"mod api {
          impl Engine for Runner {
            fn dispatch(&self) {
              crate::p::run();
              self.run();
              <Runner as Engine>::run(self);
              (callback)();
              table[0]();
              fake!(run());
              let message = "run()";
            }
          }
        }"#;
        let calls = extract(source).unwrap();
        assert_eq!(
            calls
                .iter()
                .map(|call| call.written_path.as_str())
                .collect::<Vec<_>>(),
            ["crate::p::run", "run", "Engine::run", "callback"]
        );
        assert!(matches!(calls[1].dispatch, Dispatch::MethodSyntax));
        assert!(matches!(calls[2].dispatch, Dispatch::QualifiedPath));
        assert_eq!(calls[2].written_self_type.as_deref(), Some("Runner"));
        assert!(
            calls
                .iter()
                .all(|call| call.enclosing_function.as_deref() == Some("api::Runner::dispatch"))
        );
        assert!(
            calls
                .iter()
                .all(|call| call.enclosing_impl_trait.as_deref() == Some("Engine"))
        );
    }

    #[test]
    fn handles_inner_functions_and_labels_top_level_calls_without_a_caller() {
        let source = "const N: u32 = seed(); fn outer() { fn inner() { target(); } inner(); }";
        let calls = extract(source).unwrap();
        assert_eq!(calls[0].enclosing_function, None);
        assert_eq!(calls[1].enclosing_function.as_deref(), Some("outer::inner"));
        assert_eq!(calls[2].enclosing_function.as_deref(), Some("outer"));
    }
}
