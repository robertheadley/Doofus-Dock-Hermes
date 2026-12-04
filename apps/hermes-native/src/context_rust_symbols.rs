//! Syntax-only Rust definition extraction. Never compile or expand code.

use proc_macro2::{LineColumn, TokenStream, TokenTree};
use serde::{Deserialize, Serialize};
use syn::{Ident, ImplItem, Item, TraitItem, Type, spanned::Spanned};

const MAX_NESTING: usize = 48;
const MAX_TOKENS: usize = 50_000;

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

pub(crate) fn path_name(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

fn emit(
    symbols: &mut Vec<Symbol>,
    scope: &[String],
    ident: &Ident,
    kind: SymbolKind,
    trait_name: Option<&str>,
) {
    let name = ident.to_string();
    let qualified_name = if scope.is_empty() {
        name.clone()
    } else {
        format!("{}::{name}", scope.join("::"))
    };
    symbols.push(Symbol {
        name,
        qualified_name,
        kind,
        declared_trait: trait_name.map(str::to_owned),
        start: ident.span().start(),
        region: None,
    });
}

fn declarations(items: &[Item], scope: &mut Vec<String>, symbols: &mut Vec<Symbol>) {
    use SymbolKind as Kind;
    for item in items {
        match item {
            Item::Fn(item) => {
                emit(symbols, scope, &item.sig.ident, Kind::Function, None);
                if let Some(symbol) = symbols.last_mut() {
                    symbol.region = Some((
                        item.span().start(),
                        item.block.brace_token.span.close().end(),
                    ));
                }
            }
            Item::Struct(item) => emit(symbols, scope, &item.ident, Kind::Struct, None),
            Item::Union(item) => emit(symbols, scope, &item.ident, Kind::Union, None),
            Item::Type(item) => emit(symbols, scope, &item.ident, Kind::TypeAlias, None),
            Item::Const(item) => emit(symbols, scope, &item.ident, Kind::Constant, None),
            Item::Static(item) => emit(symbols, scope, &item.ident, Kind::Static, None),
            Item::Macro(item) => {
                if let Some(ident) = &item.ident {
                    emit(symbols, scope, ident, Kind::Macro, None);
                }
            }
            Item::Mod(item) => {
                emit(symbols, scope, &item.ident, Kind::Module, None);
                if let Some((_, items)) = &item.content {
                    scope.push(item.ident.to_string());
                    declarations(items, scope, symbols);
                    scope.pop();
                }
            }
            Item::Enum(item) => {
                emit(symbols, scope, &item.ident, Kind::Enum, None);
                scope.push(item.ident.to_string());
                for variant in &item.variants {
                    emit(symbols, scope, &variant.ident, Kind::EnumVariant, None);
                }
                scope.pop();
            }
            Item::Trait(item) => {
                emit(symbols, scope, &item.ident, Kind::Trait, None);
                scope.push(item.ident.to_string());
                for member in &item.items {
                    match member {
                        TraitItem::Fn(item) => {
                            emit(symbols, scope, &item.sig.ident, Kind::Method, None)
                        }
                        TraitItem::Type(item) => {
                            emit(symbols, scope, &item.ident, Kind::AssociatedType, None)
                        }
                        TraitItem::Const(item) => {
                            emit(symbols, scope, &item.ident, Kind::AssociatedConstant, None)
                        }
                        _ => {}
                    }
                }
                scope.pop();
            }
            Item::Impl(item) => {
                let Type::Path(path) = item.self_ty.as_ref() else {
                    continue;
                };
                let owner = path_name(&path.path);
                if owner.is_empty() || path.qself.is_some() {
                    continue;
                }
                let trait_name = item.trait_.as_ref().map(|(_, path, _)| path_name(path));
                scope.push(owner);
                for member in &item.items {
                    match member {
                        ImplItem::Fn(item) => emit(
                            symbols,
                            scope,
                            &item.sig.ident,
                            Kind::Method,
                            trait_name.as_deref(),
                        ),
                        ImplItem::Type(item) => emit(
                            symbols,
                            scope,
                            &item.ident,
                            Kind::AssociatedType,
                            trait_name.as_deref(),
                        ),
                        ImplItem::Const(item) => emit(
                            symbols,
                            scope,
                            &item.ident,
                            Kind::AssociatedConstant,
                            trait_name.as_deref(),
                        ),
                        _ => {}
                    }
                }
                scope.pop();
            }
            _ => {}
        }
    }
}

pub(crate) fn parse(source: &str) -> Result<syn::File, ()> {
    let input = source.strip_prefix('\u{feff}').unwrap_or(source);
    // Keep the original line number after a script shebang. Inner Rust
    // attributes (e.g. #![allow(...)]) are part of the syntax.
    let input = match input.strip_prefix("#!") {
        Some(rest) if !rest.trim_start().starts_with('[') => {
            input.find('\n').map_or("", |index| &input[index..])
        }
        _ => input,
    };
    let tokens: TokenStream = input.parse().map_err(|_| ())?;
    let mut pending = vec![(0_usize, tokens.clone().into_iter())];
    let mut total = 0;
    while let Some((depth, items)) = pending.last_mut() {
        let depth = *depth;
        let Some(token) = items.next() else {
            pending.pop();
            continue;
        };
        total += 1;
        if total > MAX_TOKENS {
            return Err(());
        }
        if let TokenTree::Group(group) = token {
            if depth == MAX_NESTING {
                return Err(());
            }
            pending.push((depth + 1, group.stream().into_iter()));
        }
    }
    syn::parse2(tokens).map_err(|_| ())
}

pub(crate) fn extract(source: &str) -> Result<Vec<Symbol>, ()> {
    Ok(from_parsed(&parse(source)?))
}

pub(crate) fn from_parsed(parsed: &syn::File) -> Vec<Symbol> {
    let mut output = Vec::new();
    declarations(&parsed.items, &mut Vec::new(), &mut output);
    // Output is deterministic even when different item types use alternate visitors.
    output.sort_by_key(|symbol| symbol.start);
    output
}

pub(crate) fn utf8_column(start: LineColumn, name: &str, line: &str) -> Option<usize> {
    // proc_macro2 columns count UTF-8 characters, while the CLI reports
    // byte columns. The BOM was removed during parsing, not on disk.
    let bom = usize::from(start.line == 1 && line.starts_with('\u{feff}'));
    let (byte, _) = line.char_indices().nth(start.column + bom)?;
    // Validate the parser position against the committed line before use.
    line[byte..].starts_with(name).then_some(byte + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_nested_and_associated_definitions_without_macro_expansion() {
        let source = "mod api { struct Café; impl Engine for Café { fn run(&self) {} } fake!(fn invented() {}); }";
        let symbols = extract(source).unwrap();
        assert_eq!(
            symbols
                .iter()
                .map(|s| s.qualified_name.as_str())
                .collect::<Vec<_>>(),
            ["api", "api::Café", "api::Café::run"]
        );
        let method = &symbols[2];
        assert_eq!(method.kind, SymbolKind::Method);
        assert_eq!(method.declared_trait.as_deref(), Some("Engine"));
        assert_eq!(
            utf8_column(method.start, &method.name, source),
            source.find("run").map(|n| n + 1)
        );
    }

    #[test]
    fn tracks_original_lines_with_bom_or_shebang_and_rejects_bad_syntax() {
        let source = "\u{feff}fn item() {}";
        let symbols = extract(source).unwrap();
        assert_eq!(
            utf8_column(symbols[0].start, &symbols[0].name, source),
            Some(7)
        );
        let symbols = extract("#!/usr/bin/env run\r\nfn later() {}").unwrap();
        assert_eq!(symbols[0].start.line, 2);
        assert_eq!(
            utf8_column(symbols[0].start, &symbols[0].name, "fn later() {}"),
            Some(4)
        );
        assert!(extract("fn malformed( {").is_err());
        assert!(
            extract(&format!(
                "fn f() {{ {}1{}; }}",
                "(".repeat(50),
                ")".repeat(50)
            ))
            .is_err()
        );
    }
}
