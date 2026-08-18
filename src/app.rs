#![allow(non_snake_case)]

use crate::components::QueryRow;
use crate::models::{clean_nodes_for_export, ensure_trailing_placeholders, validate_query, QueryNode, ValidationError};
use dioxus::prelude::*;
use wasm_bindgen::JsCast;

fn trigger_download(filename: &str, content: &str) {
    let window = web_sys::window().unwrap();
    let document = window.document().unwrap();

    let array = js_sys::Array::new();
    array.push(&wasm_bindgen::JsValue::from_str(content));

    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/json");

    let blob = web_sys::Blob::new_with_str_sequence_and_options(&array, &options).unwrap();
    let url = web_sys::Url::create_object_url_with_blob(&blob).unwrap();

    let a = document
        .create_element("a")
        .unwrap()
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .unwrap();
    a.set_href(&url);
    a.set_download(filename);
    a.click();

    web_sys::Url::revoke_object_url(&url).unwrap();
}

fn run_validation(
    current_nodes: &[QueryNode],
    mut is_valid: Signal<bool>,
    mut validation_errors: Signal<Vec<ValidationError>>,
) {
    let val = validate_query(current_nodes);
    is_valid.set(val.is_valid);
    validation_errors.set(val.errors);
}

pub fn App() -> Element {
    let mut nodes = use_signal(|| vec![QueryNode::default()]);
    let validation_errors: Signal<Vec<ValidationError>> = use_signal(Vec::new);
    let is_valid = use_signal(|| true);
    // Incremented each time the user imports a file; changing the key forces
    // all QueryRow components to remount fresh, avoiding stale local state.
    let mut import_gen = use_signal(|| 0u32);

    // ── node update handler ──────────────────────────────────────────

    let mut on_update = move |idx: usize, updated_node: QueryNode| {
        let is_empty = updated_node.field_name.is_empty();
        let is_last = idx == nodes.read().len() - 1;

        if is_empty && !is_last {
            // Remove the row if it was cleared and it's not the placeholder row
            nodes.write().remove(idx);
        } else if is_empty && is_last {
            nodes.write()[idx] = QueryNode::default();
        } else {
            nodes.write()[idx] = updated_node;
        }

        // Ensure there is exactly 1 empty row at the end
        let needs_empty = match nodes.read().last() {
            Some(node) => !node.field_name.is_empty(),
            None => true,
        };
        if needs_empty {
            nodes.write().push(QueryNode::default());
        }

        run_validation(&nodes.read(), is_valid, validation_errors);
    };

    // ── export ───────────────────────────────────────────────────────

    let export_query = move |_| {
        if !*is_valid.read() {
            return;
        }

        let clean_export = clean_nodes_for_export(&nodes.read());
        let content = serde_json::to_string_pretty(&clean_export).unwrap_or_default();
        trigger_download("query.json", &content);
    };

    // ── derived state ────────────────────────────────────────────────

    let total_errors = validation_errors.read().len();
    let valid = *is_valid.read();
    let btn_class = if valid { "btn primary" } else { "btn primary disabled" };

    // Pre-clone node list for iteration (avoids holding borrow in rsx).
    let node_list = nodes.read().clone();

    rsx! {
        style { "{include_str!(\"../assets/styles.css\")}" }
        main {
            class: "container",

            div {
                class: "header",
                h1 { "Custom JSON Query Builder" }
                div {
                    class: "actions",
                    input {
                        r#type: "file",
                        accept: ".json",
                        id: "import-file",
                        style: "display: none;",
                        onchange: move |evt| {
                            let files = evt.files();
                            if let Some(file) = files.into_iter().next() {
                                spawn(async move {
                                    if let Ok(content) = file.read_string().await {
                                        if let Ok(mut imported_nodes) = serde_json::from_str::<Vec<QueryNode>>(&content) {
                                            // Ensure container children all have trailing empty rows.
                                            ensure_trailing_placeholders(&mut imported_nodes);
                                            // Ensure top-level ends with exactly one empty row.
                                            if imported_nodes.last().map_or(true, |n| !n.field_name.is_empty()) {
                                                imported_nodes.push(QueryNode::default());
                                            }
                                            // Bump generation → all QueryRow keys change → fresh remount.
                                            import_gen.set(import_gen() + 1);
                                            nodes.set(imported_nodes.clone());
                                            run_validation(&imported_nodes, is_valid, validation_errors);
                                        } else {
                                            web_sys::console::log_1(&"Failed to parse JSON".into());
                                        }
                                    }
                                });
                            }
                        }
                    }
                    label {
                        class: "btn secondary",
                        r#for: "import-file",
                        "Import Query"
                    }
                    button {
                        class: "{btn_class}",
                        disabled: !valid,
                        onclick: export_query,
                        "Generate Query"
                    }
                }
            }

            if total_errors > 0 {
                div {
                    class: "global-error-banner",
                    span { "⚠ {total_errors} validation error(s) — fix highlighted fields before generating." }
                }
            }

            div {
                class: "query-builder",
                for (i, nd) in node_list.iter().enumerate() {
                    {
                        let node_clone = nd.clone();
                        let gen = *import_gen.read();
                        let all_errors = validation_errors.read().clone();

                        rsx! {
                            QueryRow {
                                key: "{gen}_{i}",
                                node: node_clone,
                                on_update: move |n| on_update(i, n),
                                all_errors: all_errors,
                                depth: 0,
                            }
                        }
                    }
                }
            }
        }
    }
}