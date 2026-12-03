use doofusdock_core::{
    SemanticBlock, SemanticContentDocument, SemanticExtensionDeclaration,
    SemanticExtensionDefinition, SemanticExtensionFallbackPolicy, SemanticExtensionLocation,
    SemanticExtensionPayloadKind, SemanticExtensionPayloadSchema, SemanticExtensionRegistry,
    SemanticInline, SemanticInlineKind, SemanticSourceRange, SemanticStructuredListItem,
    SemanticTableCell, SemanticTableCellAlignment, SemanticTableRow,
    UnknownSemanticExtensionPolicy,
};

fn declaration(
    namespace: &str,
    name: &str,
    location: SemanticExtensionLocation,
    payload_kind: SemanticExtensionPayloadKind,
) -> SemanticExtensionDeclaration {
    SemanticExtensionDeclaration {
        namespace: namespace.into(),
        name: name.into(),
        version: 1,
        locations: vec![location],
        payload_kind,
        fallback: SemanticExtensionFallbackPolicy::PreserveOpaquePayload,
    }
}

fn block_document(payload: serde_json::Value) -> SemanticContentDocument {
    SemanticContentDocument::new(
        "extension-test",
        4,
        vec![SemanticBlock::Extension {
            id: "custom-block".into(),
            range: SemanticSourceRange {
                start_byte: 0,
                end_byte: 4,
            },
            namespace: "example.org".into(),
            name: "widget".into(),
            payload,
        }],
    )
}

fn inline_document(payload: serde_json::Value) -> SemanticContentDocument {
    SemanticContentDocument::new(
        "extension-inline",
        4,
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: SemanticSourceRange {
                start_byte: 0,
                end_byte: 4,
            },
            content: vec![SemanticInline {
                id: "custom-inline".into(),
                range: SemanticSourceRange {
                    start_byte: 0,
                    end_byte: 4,
                },
                content: SemanticInlineKind::Extension {
                    namespace: "example.org".into(),
                    name: "token".into(),
                    payload,
                },
            }],
        }],
    )
}

#[test]
fn unknown_extensions_are_preserved_by_default_and_can_be_rejected() {
    let document = block_document(serde_json::json!({"opaque": true}));
    assert!(
        SemanticExtensionRegistry::default()
            .validate_document(&document)
            .is_ok()
    );
    let strict = SemanticExtensionRegistry::new(UnknownSemanticExtensionPolicy::Reject);
    assert!(
        strict
            .validate_document(&document)
            .unwrap_err()
            .0
            .contains("unregistered")
    );
}

#[test]
fn registered_extensions_enforce_location_and_payload_kind() {
    let mut registry = SemanticExtensionRegistry::default();
    registry
        .register(declaration(
            "example.org",
            "widget",
            SemanticExtensionLocation::Block,
            SemanticExtensionPayloadKind::Object,
        ))
        .unwrap();
    assert!(
        registry
            .validate_document(&block_document(serde_json::json!({"ok": true})))
            .is_ok()
    );
    assert!(
        registry
            .validate_document(&block_document(serde_json::json!("wrong")))
            .unwrap_err()
            .0
            .contains("payload")
    );

    let mut inline_only = SemanticExtensionRegistry::default();
    inline_only
        .register(declaration(
            "example.org",
            "widget",
            SemanticExtensionLocation::Inline,
            SemanticExtensionPayloadKind::Any,
        ))
        .unwrap();
    assert!(
        inline_only
            .validate_document(&block_document(serde_json::json!(null)))
            .unwrap_err()
            .0
            .contains("not allowed")
    );
    assert!(
        inline_only
            .validate_document(&inline_document(serde_json::json!(null)))
            .is_ok()
    );
}

#[test]
fn registered_inline_extensions_are_validated_through_formatting_wrappers() {
    let mut registry = SemanticExtensionRegistry::default();
    registry
        .register(declaration(
            "example.org",
            "token",
            SemanticExtensionLocation::Inline,
            SemanticExtensionPayloadKind::String,
        ))
        .unwrap();
    let wrapped = |payload| {
        SemanticContentDocument::new(
            "wrapped-extension",
            4,
            vec![SemanticBlock::Paragraph {
                id: "paragraph".into(),
                range: SemanticSourceRange {
                    start_byte: 0,
                    end_byte: 4,
                },
                content: vec![SemanticInline {
                    id: "emphasis".into(),
                    range: SemanticSourceRange {
                        start_byte: 0,
                        end_byte: 4,
                    },
                    content: SemanticInlineKind::Emphasis {
                        content: vec![SemanticInline {
                            id: "token".into(),
                            range: SemanticSourceRange {
                                start_byte: 0,
                                end_byte: 4,
                            },
                            content: SemanticInlineKind::Extension {
                                namespace: "example.org".into(),
                                name: "token".into(),
                                payload,
                            },
                        }],
                    },
                }],
            }],
        )
    };
    assert!(
        registry
            .validate_document(&wrapped(serde_json::json!("accepted")))
            .is_ok()
    );
    assert!(
        registry
            .validate_document(&wrapped(serde_json::json!({"wrong": true})))
            .unwrap_err()
            .0
            .contains("payload")
    );
}

#[test]
fn registered_block_extensions_are_validated_inside_recursive_structured_lists() {
    let nested_document = |payload| {
        SemanticContentDocument::new(
            "structured-list-extension",
            4,
            vec![SemanticBlock::StructuredList {
                id: "list".into(),
                range: SemanticSourceRange {
                    start_byte: 0,
                    end_byte: 4,
                },
                ordered: false,
                start: None,
                tight: true,
                items: vec![SemanticStructuredListItem {
                    id: "item".into(),
                    range: SemanticSourceRange {
                        start_byte: 0,
                        end_byte: 4,
                    },
                    task_state: None,
                    blocks: vec![SemanticBlock::BlockQuote {
                        id: "quote".into(),
                        range: SemanticSourceRange {
                            start_byte: 0,
                            end_byte: 4,
                        },
                        blocks: vec![SemanticBlock::Extension {
                            id: "nested-extension".into(),
                            range: SemanticSourceRange {
                                start_byte: 0,
                                end_byte: 4,
                            },
                            namespace: "example.org".into(),
                            name: "widget".into(),
                            payload,
                        }],
                    }],
                }],
            }],
        )
    };
    let mut registry = SemanticExtensionRegistry::default();
    registry
        .register(declaration(
            "example.org",
            "widget",
            SemanticExtensionLocation::Block,
            SemanticExtensionPayloadKind::Object,
        ))
        .unwrap();
    assert!(
        registry
            .validate_document(&nested_document(serde_json::json!({"valid": true})))
            .is_ok()
    );
    assert!(
        registry
            .validate_document(&nested_document(serde_json::json!("wrong-kind")))
            .unwrap_err()
            .0
            .contains("payload")
    );

    let rejecting = SemanticExtensionRegistry::new(UnknownSemanticExtensionPolicy::Reject);
    assert!(
        rejecting
            .validate_document(&nested_document(serde_json::json!({"unknown": true})))
            .unwrap_err()
            .0
            .contains("unregistered")
    );
}

#[test]
fn nested_extension_payload_schemas_validate_required_fields_types_and_array_bounds() {
    use std::collections::BTreeMap;

    let value_item = SemanticExtensionPayloadSchema::Object {
        properties: BTreeMap::from([("value".into(), SemanticExtensionPayloadSchema::Number)]),
        required: vec!["value".into()],
        additional_properties: false,
    };
    let schema = SemanticExtensionPayloadSchema::Object {
        properties: BTreeMap::from([
            ("title".into(), SemanticExtensionPayloadSchema::String),
            (
                "series".into(),
                SemanticExtensionPayloadSchema::Array {
                    items: Box::new(value_item),
                    max_items: Some(2),
                },
            ),
        ]),
        required: vec!["title".into(), "series".into()],
        additional_properties: false,
    };
    let definition = SemanticExtensionDefinition {
        declaration: declaration(
            "example.org",
            "widget",
            SemanticExtensionLocation::Block,
            SemanticExtensionPayloadKind::Object,
        ),
        payload_schema: Some(schema),
    };
    let mut registry = SemanticExtensionRegistry::default();
    registry.register_definition(definition.clone()).unwrap();

    let valid = block_document(serde_json::json!({
        "title": "temperature",
        "series": [{"value": 21.5}]
    }));
    assert!(registry.validate_document(&valid).is_ok());

    for invalid in [
        serde_json::json!({"series": []}),
        serde_json::json!({"title": "temperature", "series": [{"value": "hot"}]}),
        serde_json::json!({"title": "temperature", "series": [], "extra": true}),
        serde_json::json!({"title": "temperature", "series": [{"value": 1}, {"value": 2}, {"value": 3}]}),
    ] {
        assert!(
            registry
                .validate_document(&block_document(invalid))
                .is_err()
        );
    }

    let snapshot = registry.snapshot_definitions();
    assert_eq!(snapshot, vec![definition.clone()]);
    let encoded = serde_json::to_vec(&snapshot).unwrap();
    let decoded: Vec<SemanticExtensionDefinition> = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(decoded, snapshot);
}

#[test]
fn nested_extension_schemas_validate_inline_extensions_inside_table_cells() {
    use std::collections::BTreeMap;

    let definition = SemanticExtensionDefinition {
        declaration: declaration(
            "example.org",
            "table-token",
            SemanticExtensionLocation::Inline,
            SemanticExtensionPayloadKind::Object,
        ),
        payload_schema: Some(SemanticExtensionPayloadSchema::Object {
            properties: BTreeMap::from([("label".into(), SemanticExtensionPayloadSchema::String)]),
            required: vec!["label".into()],
            additional_properties: false,
        }),
    };
    let mut registry = SemanticExtensionRegistry::default();
    registry.register_definition(definition).unwrap();
    let extension = |id: &str, payload| SemanticInline {
        id: id.into(),
        range: SemanticSourceRange {
            start_byte: 0,
            end_byte: 1,
        },
        content: SemanticInlineKind::Extension {
            namespace: "example.org".into(),
            name: "table-token".into(),
            payload,
        },
    };
    let document = |header_payload, body_payload| {
        SemanticContentDocument::new(
            "table-extension",
            1,
            vec![SemanticBlock::Table {
                id: "table".into(),
                range: SemanticSourceRange {
                    start_byte: 0,
                    end_byte: 1,
                },
                header: SemanticTableRow {
                    id: "header-row".into(),
                    range: SemanticSourceRange {
                        start_byte: 0,
                        end_byte: 1,
                    },
                    cells: vec![SemanticTableCell {
                        id: "header-cell".into(),
                        range: SemanticSourceRange {
                            start_byte: 0,
                            end_byte: 1,
                        },
                        alignment: SemanticTableCellAlignment::None,
                        content: vec![extension("header-extension", header_payload)],
                    }],
                },
                rows: vec![SemanticTableRow {
                    id: "body-row".into(),
                    range: SemanticSourceRange {
                        start_byte: 0,
                        end_byte: 1,
                    },
                    cells: vec![SemanticTableCell {
                        id: "body-cell".into(),
                        range: SemanticSourceRange {
                            start_byte: 0,
                            end_byte: 1,
                        },
                        alignment: SemanticTableCellAlignment::None,
                        content: vec![extension("body-extension", body_payload)],
                    }],
                }],
            }],
        )
    };
    assert!(
        registry
            .validate_document(&document(
                serde_json::json!({"label": "header"}),
                serde_json::json!({"label": "body"}),
            ))
            .is_ok()
    );
    assert!(
        registry
            .validate_document(&document(
                serde_json::json!({"label": "header"}),
                serde_json::json!({"extra": true}),
            ))
            .is_err()
    );

    let mut quote_registry = SemanticExtensionRegistry::default();
    quote_registry
        .register_definition(SemanticExtensionDefinition {
            declaration: declaration(
                "example.org",
                "quote-callout",
                SemanticExtensionLocation::Block,
                SemanticExtensionPayloadKind::Object,
            ),
            payload_schema: Some(SemanticExtensionPayloadSchema::Object {
                properties: BTreeMap::from([(
                    "kind".into(),
                    SemanticExtensionPayloadSchema::String,
                )]),
                required: vec!["kind".into()],
                additional_properties: false,
            }),
        })
        .unwrap();
    let quoted_doc = |payload| {
        SemanticContentDocument::new(
            "quote-extension",
            1,
            vec![SemanticBlock::BlockQuote {
                id: "outer-quote".into(),
                range: SemanticSourceRange {
                    start_byte: 0,
                    end_byte: 1,
                },
                blocks: vec![SemanticBlock::Extension {
                    id: "quoted-ext".into(),
                    range: SemanticSourceRange {
                        start_byte: 0,
                        end_byte: 1,
                    },
                    namespace: "example.org".into(),
                    name: "quote-callout".into(),
                    payload,
                }],
            }],
        )
    };
    assert!(
        quote_registry
            .validate_document(&quoted_doc(serde_json::json!({"kind": "note"})))
            .is_ok()
    );
    assert!(
        quote_registry
            .validate_document(&quoted_doc(serde_json::json!({"kind": 42})))
            .is_err()
    );
}

#[test]
fn nested_extension_schema_registration_rejects_inconsistent_or_unbounded_shapes() {
    use std::collections::BTreeMap;

    let base_declaration = declaration(
        "example.org",
        "widget",
        SemanticExtensionLocation::Block,
        SemanticExtensionPayloadKind::Object,
    );
    let mut registry = SemanticExtensionRegistry::default();
    let wrong_root = SemanticExtensionDefinition {
        declaration: base_declaration.clone(),
        payload_schema: Some(SemanticExtensionPayloadSchema::Array {
            items: Box::new(SemanticExtensionPayloadSchema::Any),
            max_items: None,
        }),
    };
    assert!(registry.register_definition(wrong_root).is_err());

    let missing_property = SemanticExtensionDefinition {
        declaration: base_declaration.clone(),
        payload_schema: Some(SemanticExtensionPayloadSchema::Object {
            properties: BTreeMap::new(),
            required: vec!["missing".into()],
            additional_properties: false,
        }),
    };
    assert!(registry.register_definition(missing_property).is_err());

    let too_many_items = SemanticExtensionDefinition {
        declaration: base_declaration.clone(),
        payload_schema: Some(SemanticExtensionPayloadSchema::Object {
            properties: BTreeMap::from([(
                "items".into(),
                SemanticExtensionPayloadSchema::Array {
                    items: Box::new(SemanticExtensionPayloadSchema::Any),
                    max_items: Some(doofusdock_core::MAX_SEMANTIC_EXTENSION_SCHEMA_ARRAY_ITEMS + 1),
                },
            )]),
            required: Vec::new(),
            additional_properties: false,
        }),
    };
    assert!(registry.register_definition(too_many_items).is_err());

    let depth_declaration = declaration(
        "example.org",
        "deep",
        SemanticExtensionLocation::Block,
        SemanticExtensionPayloadKind::Any,
    );
    let mut too_deep = SemanticExtensionPayloadSchema::Any;
    for _ in 0..=doofusdock_core::MAX_SEMANTIC_EXTENSION_SCHEMA_DEPTH {
        too_deep = SemanticExtensionPayloadSchema::Array {
            items: Box::new(too_deep),
            max_items: None,
        };
    }
    assert!(
        registry
            .register_definition(SemanticExtensionDefinition {
                declaration: depth_declaration.clone(),
                payload_schema: Some(too_deep),
            })
            .is_err()
    );

    fn branched_schema(depth: usize) -> SemanticExtensionPayloadSchema {
        if depth == 0 {
            return SemanticExtensionPayloadSchema::Null;
        }
        SemanticExtensionPayloadSchema::Object {
            properties: (0..4)
                .map(|index| (format!("branch_{index}"), branched_schema(depth - 1)))
                .collect(),
            required: Vec::new(),
            additional_properties: false,
        }
    }
    let too_many_nodes = branched_schema(4);
    let node_declaration = declaration(
        "example.org",
        "nodes",
        SemanticExtensionLocation::Block,
        SemanticExtensionPayloadKind::Object,
    );
    assert!(
        registry
            .register_definition(SemanticExtensionDefinition {
                declaration: node_declaration,
                payload_schema: Some(too_many_nodes),
            })
            .is_err()
    );

    let too_many_properties = SemanticExtensionPayloadSchema::Object {
        properties: (0..=doofusdock_core::MAX_SEMANTIC_EXTENSION_SCHEMA_PROPERTIES)
            .map(|index| {
                (
                    format!("field_{index}"),
                    SemanticExtensionPayloadSchema::Null,
                )
            })
            .collect(),
        required: Vec::new(),
        additional_properties: false,
    };
    let property_declaration = declaration(
        "example.org",
        "properties",
        SemanticExtensionLocation::Block,
        SemanticExtensionPayloadKind::Object,
    );
    assert!(
        registry
            .register_definition(SemanticExtensionDefinition {
                declaration: property_declaration,
                payload_schema: Some(too_many_properties),
            })
            .is_err()
    );
}

#[test]
fn legacy_extension_definitions_keep_the_original_serialized_shape() {
    let legacy_declaration = declaration(
        "example.org",
        "legacy",
        SemanticExtensionLocation::Block,
        SemanticExtensionPayloadKind::Object,
    );
    let value = serde_json::to_value(&legacy_declaration).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "namespace": "example.org",
            "name": "legacy",
            "version": 1,
            "locations": ["block"],
            "payload_kind": "object",
            "fallback": "preserve_opaque_payload"
        })
    );
    assert!(value.get("payload_schema").is_none());
    let decoded: SemanticExtensionDeclaration = serde_json::from_value(value).unwrap();
    assert_eq!(decoded, legacy_declaration);

    let definition = SemanticExtensionDefinition::new(legacy_declaration);
    let wrapped = serde_json::to_value(&definition).unwrap();
    assert!(wrapped.get("payload_schema").is_none());
    let decoded: SemanticExtensionDefinition = serde_json::from_value(wrapped).unwrap();
    assert_eq!(decoded, definition);

    let any_schema = SemanticExtensionDefinition {
        declaration: declaration(
            "example.org",
            "any",
            SemanticExtensionLocation::Block,
            SemanticExtensionPayloadKind::Object,
        ),
        payload_schema: Some(SemanticExtensionPayloadSchema::Any),
    };
    let mut registry = SemanticExtensionRegistry::default();
    registry.register_definition(any_schema).unwrap();
    assert!(
        registry
            .validate_document(&block_document(serde_json::json!({"kept": true})))
            .is_ok()
    );
}

#[test]
fn registration_rejects_malformed_or_duplicate_declarations_and_freeze_is_stable() {
    let mut registry = SemanticExtensionRegistry::default();
    let valid = declaration(
        "example.org",
        "widget",
        SemanticExtensionLocation::Block,
        SemanticExtensionPayloadKind::Object,
    );
    registry.register(valid.clone()).unwrap();
    assert!(
        registry
            .register(valid.clone())
            .unwrap_err()
            .0
            .contains("duplicate")
    );
    assert!(
        registry
            .register(declaration(
                "bad namespace",
                "widget",
                SemanticExtensionLocation::Block,
                SemanticExtensionPayloadKind::Object,
            ))
            .is_err()
    );
    let mut zero_version = valid.clone();
    zero_version.version = 0;
    assert!(registry.register(zero_version).is_err());
    let mut too_many_locations = valid.clone();
    too_many_locations.locations = vec![
        SemanticExtensionLocation::Block,
        SemanticExtensionLocation::Inline,
        SemanticExtensionLocation::Block,
    ];
    assert!(
        registry
            .register(too_many_locations)
            .unwrap_err()
            .0
            .contains("more locations")
    );

    assert_eq!(registry.snapshot(), vec![valid.clone()]);
    assert_eq!(registry.get("example.org", "widget"), Some(&valid));
    registry.freeze();
    assert!(registry.is_frozen());
    assert!(
        registry
            .register(declaration(
                "example.org",
                "another",
                SemanticExtensionLocation::Block,
                SemanticExtensionPayloadKind::Any,
            ))
            .unwrap_err()
            .0
            .contains("frozen")
    );
}

#[test]
fn declaration_json_rejects_unknown_fields() {
    let raw = serde_json::json!({
        "namespace": "example.org",
        "name": "widget",
        "version": 1,
        "locations": ["block"],
        "payload_kind": "object",
        "fallback": "preserve_opaque_payload",
        "execute": true
    });
    assert!(serde_json::from_value::<SemanticExtensionDeclaration>(raw).is_err());
}
