use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Comparison operators for field matching (Kibana / CLS style log queries).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub enum ComparisonOperator {
    #[serde(rename = "equals")]
    Equals,
    #[serde(rename = "not equals")]
    NotEquals,
    #[serde(rename = "contains")]
    Contains,
    #[serde(rename = "not contains")]
    NotContains,
    #[serde(rename = "starts with")]
    StartsWith,
    #[serde(rename = "ends with")]
    EndsWith,
    #[serde(rename = "exists")]
    Exists,
    #[serde(rename = "not exists")]
    NotExists,
    #[serde(rename = "greater than")]
    GreaterThan,
    #[serde(rename = "less than")]
    LessThan,
    #[serde(rename = "greater or equal")]
    GreaterOrEqual,
    #[serde(rename = "less or equal")]
    LessOrEqual,
    #[serde(rename = "in")]
    In,
    #[serde(rename = "not in")]
    NotIn,
    #[serde(rename = "regex")]
    Regex,
    #[serde(rename = "wildcard")]
    Wildcard,
    #[serde(rename = "range")]
    Range,
}

impl ComparisonOperator {
    /// Returns true if this operator requires no user-supplied value.
    #[inline]
    pub const fn is_existence_check(&self) -> bool {
        matches!(self, Self::Exists | Self::NotExists)
    }

    /// Human-readable label used in error messages.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Equals => "equals",
            Self::NotEquals => "not equals",
            Self::Contains => "contains",
            Self::NotContains => "does not contain",
            Self::StartsWith => "starts with",
            Self::EndsWith => "ends with",
            Self::Exists => "exists",
            Self::NotExists => "does not exist",
            Self::GreaterThan => "greater than",
            Self::LessThan => "less than",
            Self::GreaterOrEqual => "greater or equal",
            Self::LessOrEqual => "less or equal",
            Self::In => "in",
            Self::NotIn => "not in",
            Self::Regex => "regex",
            Self::Wildcard => "wildcard",
            Self::Range => "range",
        }
    }
}

/// Supported JSON / Log field types (matching Kibana, CLS, Elasticsearch schemas).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub enum FieldType {
    String,
    Keyword,
    Number,
    Boolean,
    Date,
    Ip,
    GeoPoint,
    Null,
    Array,
    Dictionary,
}

impl FieldType {
    /// Returns true if this type can have child nodes.
    #[inline]
    pub const fn is_container(&self) -> bool {
        matches!(self, Self::Array | Self::Dictionary)
    }
}

/// A single node in the query tree.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct QueryNode {
    pub field_name: String,
    pub operator: ComparisonOperator,
    pub field_type: FieldType,
    pub value: String,
    pub is_required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_items: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_items: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<QueryNode>>,
}

impl Default for QueryNode {
    fn default() -> Self {
        Self {
            field_name: String::new(),
            operator: ComparisonOperator::Equals,
            field_type: FieldType::String,
            value: String::new(),
            is_required: false,
            min_items: None,
            max_items: None,
            children: None,
        }
    }
}

/// A single validation error tied to a specific field.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub field_name: String,
    pub message: String,
}

/// Result of validating the full query tree.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct ValidationResult {
    pub is_valid: bool,
    pub errors: Vec<ValidationError>,
}

/// Clean a tree of nodes for export:
/// Removes internal placeholder nodes with empty field names,
/// and recursively cleans children.
pub fn clean_nodes_for_export(nodes: &[QueryNode]) -> Vec<QueryNode> {
    nodes
        .iter()
        .filter(|n| !n.field_name.trim().is_empty())
        .map(|n| {
            let mut cleaned = n.clone();
            if let Some(ref kids) = cleaned.children {
                let cleaned_kids = clean_nodes_for_export(kids);
                cleaned.children = if cleaned_kids.is_empty() {
                    None
                } else {
                    Some(cleaned_kids)
                };
            }
            cleaned
        })
        .collect()
}

/// After importing nodes, recursively ensure every container node (Array /
/// Dictionary) has a trailing empty placeholder child row so the user can
/// immediately start adding more children without an extra interaction.
pub fn ensure_trailing_placeholders(nodes: &mut Vec<QueryNode>) {
    for node in nodes.iter_mut() {
        if node.field_type.is_container() {
            let children = node.children.get_or_insert_with(Vec::new);
            ensure_trailing_placeholders(children);
            if children.last().map_or(true, |n| !n.field_name.is_empty()) {
                children.push(QueryNode::default());
            }
        }
    }
}

/// Validate a slice of top-level query nodes, recursing into children.
pub fn validate_query(nodes: &[QueryNode]) -> ValidationResult {
    let mut errors = Vec::new();
    validate_level(nodes, &mut errors);

    ValidationResult {
        is_valid: errors.is_empty(),
        errors,
    }
}

fn validate_level(nodes: &[QueryNode], errors: &mut Vec<ValidationError>) {
    // Check for duplicate field names at the current level (siblings)
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for node in nodes {
        let name = node.field_name.trim().to_lowercase();
        if !name.is_empty() {
            *name_counts.entry(name).or_default() += 1;
        }
    }

    for node in nodes {
        let name = node.field_name.trim().to_lowercase();
        if !name.is_empty() && name_counts.get(&name).copied().unwrap_or(0) > 1 {
            errors.push(ValidationError {
                field_name: node.field_name.clone(),
                message: format!("Duplicate field name '{}' at this level", node.field_name.trim()),
            });
        }

        validate_node(node, errors);
    }
}

fn validate_node(node: &QueryNode, errors: &mut Vec<ValidationError>) {
    // Skip completely empty placeholder rows (auto-expanded blanks).
    if node.field_name.is_empty()
        && node.value.is_empty()
        && node.children.as_ref().map_or(true, Vec::is_empty)
    {
        return;
    }

    if node.field_name.trim().is_empty() {
        errors.push(ValidationError {
            field_name: node.field_name.clone(),
            message: "Field name cannot be empty".into(),
        });
    }

    // Existence operators don't need a value; everything else does.
    if !node.operator.is_existence_check() && node.value.trim().is_empty() {
        errors.push(ValidationError {
            field_name: node.field_name.clone(),
            message: format!(
                "Value is required for operator '{}'",
                node.operator.label()
            ),
        });
    }

    // Container-specific bounds validation.
    if node.field_type.is_container() {
        let child_count = node.children.as_ref().map_or(0, |c| {
            // Only count non-empty children for bound checks.
            c.iter()
                .filter(|ch| !ch.field_name.is_empty())
                .count()
        });

        if let Some(min) = node.min_items {
            if child_count < min {
                errors.push(ValidationError {
                    field_name: node.field_name.clone(),
                    message: format!(
                        "Minimum {} items required, got {}",
                        min, child_count
                    ),
                });
            }
        }
        if let Some(max) = node.max_items {
            if child_count > max {
                errors.push(ValidationError {
                    field_name: node.field_name.clone(),
                    message: format!(
                        "Maximum {} items allowed, got {}",
                        max, child_count
                    ),
                });
            }
        }

        // Recurse into child level.
        if let Some(children) = &node.children {
            validate_level(children, errors);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_node(name: &str, op: ComparisonOperator, val: &str) -> QueryNode {
        QueryNode {
            field_name: name.to_string(),
            operator: op,
            field_type: FieldType::String,
            value: val.to_string(),
            is_required: false,
            min_items: None,
            max_items: None,
            children: None,
        }
    }

    #[test]
    fn duplicate_keys_on_same_level_detected() {
        let nodes = vec![
            make_node("user_id", ComparisonOperator::Equals, "123"),
            make_node("user_id", ComparisonOperator::Equals, "456"),
        ];
        let result = validate_query(&nodes);
        assert!(!result.is_valid);
        assert_eq!(result.errors.len(), 2);
        assert!(result.errors[0].message.contains("Duplicate field name 'user_id'"));
    }

    #[test]
    fn same_keys_on_different_levels_allowed() {
        let mut parent = make_node("user_id", ComparisonOperator::Exists, "");
        parent.field_type = FieldType::Dictionary;
        parent.children = Some(vec![make_node("user_id", ComparisonOperator::Equals, "123")]);
        let result = validate_query(&[parent]);
        assert!(result.is_valid);
    }

    #[test]
    fn clean_nodes_omits_empty_placeholders() {
        let nodes = vec![
            make_node("status", ComparisonOperator::Equals, "200"),
            QueryNode::default(), // empty placeholder
        ];
        let cleaned = clean_nodes_for_export(&nodes);
        assert_eq!(cleaned.len(), 1);
        assert_eq!(cleaned[0].field_name, "status");

        let json = serde_json::to_string(&cleaned[0]).unwrap();
        assert!(json.contains("\"field_name\":\"status\""));
    }

    #[test]
    fn test_ensure_trailing_placeholders() {
        let mut parent = make_node("dict_field", ComparisonOperator::Exists, "");
        parent.field_type = FieldType::Dictionary;
        parent.children = Some(vec![make_node("child1", ComparisonOperator::Equals, "val")]);
        let mut list = vec![parent];
        ensure_trailing_placeholders(&mut list);
        let kids = list[0].children.as_ref().unwrap();
        assert_eq!(kids.len(), 2);
        assert_eq!(kids[0].field_name, "child1");
        assert_eq!(kids[1].field_name, ""); // trailing empty row
    }
}
