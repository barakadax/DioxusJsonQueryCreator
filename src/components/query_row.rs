#![allow(non_snake_case)]

use crate::models::{ComparisonOperator, FieldType, QueryNode, ValidationError};
use dioxus::prelude::*;

/// A single row in the query builder tree. Renders recursively for nested
/// Array / Dictionary children.
#[component]
pub fn QueryRow(
    node: QueryNode,
    on_update: EventHandler<QueryNode>,
    all_errors: Vec<ValidationError>,
    depth: usize,
) -> Element {
    // Local mutable copy so the user can type without waiting for parent round-trips.
    let mut local = use_signal(|| node.clone());

    // Sync local when node prop changes from parent (e.g. deletion, shift, import)
    use_effect(move || {
        local.set(node.clone());
    });

    // ── helpers to read fields without holding the borrow across rsx ──
    let field_name    = local.read().field_name.clone();
    let field_type    = local.read().field_type.clone();
    let operator      = local.read().operator.clone();
    let value         = local.read().value.clone();
    let is_required   = local.read().is_required;
    let min_items_str = local.read().min_items.map(|m| m.to_string()).unwrap_or_default();
    let max_items_str = local.read().max_items.map(|m| m.to_string()).unwrap_or_default();
    let children_snapshot = local.read().children.clone();

    let node_errors: Vec<String> = all_errors
        .iter()
        .filter(|e| e.field_name == field_name && !field_name.is_empty())
        .map(|e| e.message.clone())
        .collect();
    let has_error = !node_errors.is_empty();

    let show_controls  = !field_name.is_empty();
    let show_value     = !operator.is_existence_check();
    let show_bounds    = field_type.is_container();

    // ── event handlers ───────────────────────────────────────────────

    let on_field_name_input = move |e: Event<FormData>| {
        let val = e.value();
        {
            let mut w = local.write();
            if val.is_empty() {
                *w = QueryNode::default();
            } else {
                w.field_name = val;
            }
        }
        on_update.call(local.read().clone());
    };

    let on_operator_change = move |e: Event<FormData>| {
        let op = match e.value().as_str() {
            "not equals"       => ComparisonOperator::NotEquals,
            "contains"         => ComparisonOperator::Contains,
            "not contains"     => ComparisonOperator::NotContains,
            "starts with"      => ComparisonOperator::StartsWith,
            "ends with"        => ComparisonOperator::EndsWith,
            "exists"           => ComparisonOperator::Exists,
            "not exists"       => ComparisonOperator::NotExists,
            "greater than"     => ComparisonOperator::GreaterThan,
            "less than"        => ComparisonOperator::LessThan,
            "greater or equal" => ComparisonOperator::GreaterOrEqual,
            "less or equal"    => ComparisonOperator::LessOrEqual,
            "in"               => ComparisonOperator::In,
            "not in"           => ComparisonOperator::NotIn,
            "regex"            => ComparisonOperator::Regex,
            "wildcard"         => ComparisonOperator::Wildcard,
            "range"            => ComparisonOperator::Range,
            _                  => ComparisonOperator::Equals,
        };
        local.write().operator = op;
        on_update.call(local.read().clone());
    };

    let on_field_type_change = move |e: Event<FormData>| {
        let ft = match e.value().as_str() {
            "Keyword"    => FieldType::Keyword,
            "Number"     => FieldType::Number,
            "Boolean"    => FieldType::Boolean,
            "Date"       => FieldType::Date,
            "Ip"         => FieldType::Ip,
            "GeoPoint"   => FieldType::GeoPoint,
            "Null"       => FieldType::Null,
            "Array"      => FieldType::Array,
            "Dictionary" => FieldType::Dictionary,
            _            => FieldType::String,
        };
        let is_container = ft.is_container();
        {
            let mut w = local.write();
            w.field_type = ft;
            if is_container {
                if w.children.is_none() {
                    w.children = Some(vec![QueryNode::default()]);
                }
            } else {
                w.children = None;
                w.min_items = None;
                w.max_items = None;
            }
        }
        on_update.call(local.read().clone());
    };

    let on_value_input = move |e: Event<FormData>| {
        local.write().value = e.value();
        on_update.call(local.read().clone());
    };

    let on_required_toggle = move |e: Event<FormData>| {
        local.write().is_required = e.value() == "true";
        on_update.call(local.read().clone());
    };

    let on_min_input = move |e: Event<FormData>| {
        local.write().min_items = e.value().parse().ok();
        on_update.call(local.read().clone());
    };

    let on_max_input = move |e: Event<FormData>| {
        local.write().max_items = e.value().parse().ok();
        on_update.call(local.read().clone());
    };

    // Child update closure captures `local` and handles auto add/remove of child rows
    let mut update_child = move |idx: usize, updated_child: QueryNode| {
        if let Some(children) = &mut local.write().children {
            let is_empty = updated_child.field_name.is_empty();
            let is_last = idx == children.len() - 1;

            if is_empty && !is_last {
                children.remove(idx);
            } else if is_empty && is_last {
                children[idx] = QueryNode::default();
            } else {
                children[idx] = updated_child;
            }

            let needs_empty = match children.last() {
                Some(n) => !n.field_name.is_empty(),
                None => true,
            };
            if needs_empty {
                children.push(QueryNode::default());
            }
        }
        on_update.call(local.read().clone());
    };

    // ── render ────────────────────────────────────────────────────────

    let indent_px = depth * 24;
    let row_class = if has_error { "query-row error-glow" } else { "query-row" };

    rsx! {
        div {
            class: "query-row-container",
            style: "margin-left: {indent_px}px;",

            div {
                class: "{row_class}",

                input {
                    class: "input-field name-input",
                    placeholder: "Field name",
                    value: "{field_name}",
                    oninput: on_field_name_input,
                }

                if show_controls {
                    select {
                        class: "dropdown",
                        onchange: on_field_type_change,
                        option { value: "String",     selected: field_type == FieldType::String,     "String (Text)" }
                        option { value: "Keyword",    selected: field_type == FieldType::Keyword,    "Keyword (Exact)" }
                        option { value: "Number",     selected: field_type == FieldType::Number,     "Number" }
                        option { value: "Boolean",    selected: field_type == FieldType::Boolean,    "Boolean" }
                        option { value: "Date",       selected: field_type == FieldType::Date,       "Date / Timestamp" }
                        option { value: "Ip",         selected: field_type == FieldType::Ip,         "IP Address" }
                        option { value: "GeoPoint",   selected: field_type == FieldType::GeoPoint,   "Geo Location" }
                        option { value: "Null",       selected: field_type == FieldType::Null,       "Null" }
                        option { value: "Array",      selected: field_type == FieldType::Array,      "Array" }
                        option { value: "Dictionary", selected: field_type == FieldType::Dictionary, "Dictionary (Object)" }
                    }

                    select {
                        class: "dropdown",
                        onchange: on_operator_change,
                        option { value: "equals",           selected: operator == ComparisonOperator::Equals,         "equals (=)" }
                        option { value: "not equals",       selected: operator == ComparisonOperator::NotEquals,      "not equals (!=)" }
                        option { value: "contains",         selected: operator == ComparisonOperator::Contains,       "contains" }
                        option { value: "not contains",     selected: operator == ComparisonOperator::NotContains,   "does not contain" }
                        option { value: "starts with",      selected: operator == ComparisonOperator::StartsWith,     "starts with" }
                        option { value: "ends with",        selected: operator == ComparisonOperator::EndsWith,       "ends with" }
                        option { value: "exists",           selected: operator == ComparisonOperator::Exists,         "exists" }
                        option { value: "not exists",       selected: operator == ComparisonOperator::NotExists,      "does not exist" }
                        option { value: "greater than",     selected: operator == ComparisonOperator::GreaterThan,   "greater than (>)" }
                        option { value: "less than",        selected: operator == ComparisonOperator::LessThan,      "less than (<)" }
                        option { value: "greater or equal", selected: operator == ComparisonOperator::GreaterOrEqual, "greater or equal (>=)" }
                        option { value: "less or equal",    selected: operator == ComparisonOperator::LessOrEqual,    "less or equal (<=)" }
                        option { value: "in",               selected: operator == ComparisonOperator::In,             "in (one of)" }
                        option { value: "not in",           selected: operator == ComparisonOperator::NotIn,          "not in" }
                        option { value: "regex",            selected: operator == ComparisonOperator::Regex,          "regex match" }
                        option { value: "wildcard",         selected: operator == ComparisonOperator::Wildcard,       "wildcard (*)" }
                        option { value: "range",            selected: operator == ComparisonOperator::Range,          "range (between)" }
                    }

                    if show_value {
                        input {
                            class: "input-field value-input",
                            placeholder: "Value",
                            value: "{value}",
                            oninput: on_value_input,
                        }
                    }

                    select {
                        class: "dropdown required-toggle",
                        onchange: on_required_toggle,
                        option { value: "false", selected: !is_required, "optional" }
                        option { value: "true",  selected: is_required,  "must contain" }
                    }

                    if show_bounds {
                        input {
                            class: "input-field min-max-input",
                            r#type: "number",
                            placeholder: "Min items",
                            value: "{min_items_str}",
                            oninput: on_min_input,
                        }
                        input {
                            class: "input-field min-max-input",
                            r#type: "number",
                            placeholder: "Max items",
                            value: "{max_items_str}",
                            oninput: on_max_input,
                        }
                    }
                }
            }

            // Inline error messages
            if has_error {
                div {
                    class: "error-tooltip",
                    for err in node_errors.iter() {
                        span { "{err}" }
                    }
                }
            }

            // Recursively render children for Array / Dictionary nodes
            if let Some(ref kids) = children_snapshot {
                div {
                    class: "children-container",
                    for (i, child) in kids.iter().enumerate() {
                        {
                            let child_clone = child.clone();
                            let child_depth = depth + 1;
                            let all_errors_clone = all_errors.clone();
                            rsx! {
                                QueryRow {
                                    key: "{i}",
                                    node: child_clone,
                                    on_update: move |c| update_child(i, c),
                                    all_errors: all_errors_clone,
                                    depth: child_depth,
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
