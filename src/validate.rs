use serde_json::{Map, Value};

use crate::error::{
    self, LocSegment, MSG_BOOL_TYPE, MSG_DICT_TYPE, MSG_FLOAT_PARSING, MSG_FLOAT_TYPE,
    MSG_INT_PARSING, MSG_INT_TYPE, MSG_LIST_TYPE, MSG_MODEL_TYPE_PREFIX, MSG_STRING_TYPE,
};
use crate::field::{Constraint, FieldType, describe_expected};
use crate::model::Registry;

fn push(
    items: &mut Vec<error::ErrorItem>,
    kind: &str,
    message: String,
    loc: &[LocSegment],
    input: &Value,
) {
    items.push(error::error(kind, message, loc.to_vec(), input));
}

fn is_int(value: &Value) -> bool {
    matches!(value, Value::Number(n) if n.is_i64() || n.is_u64())
}

fn as_f64(value: &Value) -> Option<f64> {
    value.as_f64()
}

/// Validates a value against a field type.
pub fn validate_value(
    input: &Value,
    ty: &FieldType,
    strict: bool,
    registry: &Registry,
    loc: &mut Vec<LocSegment>,
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    match ty {
        FieldType::Any => Some(input.clone()),
        FieldType::Str => validate_str(input, strict, loc, items),
        FieldType::Int => validate_int(input, strict, loc, items),
        FieldType::Float => validate_float(input, strict, loc, items),
        FieldType::Bool => validate_bool(input, strict, loc, items),
        FieldType::List(elem) => validate_list(input, elem, strict, registry, loc, items),
        FieldType::Dict(key, value) => {
            validate_dict(input, key, value, strict, registry, loc, items)
        }
        FieldType::Optional(inner) => {
            if input.is_null() {
                Some(Value::Null)
            } else {
                validate_value(input, inner, strict, registry, loc, items)
            }
        }
        FieldType::Union(options) => validate_union(input, options, strict, registry, loc, items),
        FieldType::Literal(values) => {
            if values.contains(input) {
                Some(input.clone())
            } else {
                let rendered: Vec<String> = values
                    .iter()
                    .map(|value| match value {
                        Value::String(text) => format!("'{text}'"),
                        other => other.to_string(),
                    })
                    .collect();
                push(
                    items,
                    "literal_error",
                    format!("Input should be {}", rendered.join(" or ")),
                    loc,
                    input,
                );
                None
            }
        }
        FieldType::ModelRef(name) => {
            let Some(model) = registry.get(name) else {
                push(
                    items,
                    "model_type",
                    format!("{MSG_MODEL_TYPE_PREFIX}{name}"),
                    loc,
                    input,
                );
                return None;
            };
            model.validate_in_collect(input, registry, items, loc)
        }
        FieldType::Recursive => {
            push(
                items,
                "model_type",
                String::from(MSG_MODEL_TYPE_PREFIX),
                loc,
                input,
            );
            None
        }
    }
}

fn validate_str(
    input: &Value,
    _strict: bool,
    loc: &[LocSegment],
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    match input {
        Value::String(text) => Some(Value::String(text.clone())),
        _ => {
            push(
                items,
                "string_type",
                String::from(MSG_STRING_TYPE),
                loc,
                input,
            );
            None
        }
    }
}

fn validate_int(
    input: &Value,
    strict: bool,
    loc: &[LocSegment],
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    if is_int(input) {
        return Some(input.clone());
    }
    if let Value::Number(number) = input {
        if !strict
            && number
                .as_f64()
                .map(|float| float.fract() == 0.0)
                .unwrap_or(false)
        {
            return Some(Value::Number(serde_json::Number::from(float_to_i64(
                number.as_f64().unwrap(),
            ))));
        }
        if number.is_f64() {
            push(
                items,
                "int_from_float",
                String::from(
                    "Input should be a valid integer, got a number with a fractional part",
                ),
                loc,
                input,
            );
            return None;
        }
    }
    if let Value::String(text) = input
        && !strict
    {
        match parse_int_str(text) {
            Some(parsed) => return Some(Value::Number(serde_json::Number::from(parsed))),
            None => {
                push(
                    items,
                    "int_parsing",
                    String::from(MSG_INT_PARSING),
                    loc,
                    input,
                );
                return None;
            }
        }
    }
    push(items, "int_type", String::from(MSG_INT_TYPE), loc, input);
    None
}

fn parse_int_str(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.contains('.') || trimmed.contains('e') || trimmed.contains('E')
    {
        return None;
    }
    trimmed.parse::<i64>().ok()
}

fn float_to_i64(float: f64) -> i64 {
    if float >= i64::MAX as f64 {
        i64::MAX
    } else if float <= i64::MIN as f64 {
        i64::MIN
    } else {
        float as i64
    }
}

fn validate_float(
    input: &Value,
    strict: bool,
    loc: &[LocSegment],
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    if input.is_number() {
        return Some(input.clone());
    }
    if let Value::String(text) = input
        && !strict
        && let Ok(parsed) = text.trim().parse::<f64>()
    {
        return Some(serde_json::Number::from_f64(parsed).map_or(Value::Null, Value::Number));
    }
    let (kind, message) = if strict || !input.is_string() {
        ("float_type", String::from(MSG_FLOAT_TYPE))
    } else {
        ("float_parsing", String::from(MSG_FLOAT_PARSING))
    };
    push(items, kind, message, loc, input);
    None
}

fn validate_bool(
    input: &Value,
    strict: bool,
    loc: &[LocSegment],
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    if let Value::Bool(flag) = input {
        return Some(Value::Bool(*flag));
    }
    if !strict {
        match input {
            Value::Number(number) if is_int(input) => {
                let raw = number.as_i64().unwrap_or(-1);
                if raw == 0 || raw == 1 {
                    return Some(Value::Bool(raw == 1));
                }
            }
            Value::String(text) => match text.to_lowercase().as_str() {
                "true" | "yes" | "on" | "1" => return Some(Value::Bool(true)),
                "false" | "no" | "off" | "0" => return Some(Value::Bool(false)),
                _ => {}
            },
            _ => {}
        }
        push(
            items,
            "bool_parsing",
            String::from(MSG_BOOL_TYPE),
            loc,
            input,
        );
        return None;
    }
    push(items, "bool_type", String::from(MSG_BOOL_TYPE), loc, input);
    None
}

fn validate_list(
    input: &Value,
    elem: &FieldType,
    strict: bool,
    registry: &Registry,
    loc: &mut Vec<LocSegment>,
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    let Some(list) = input.as_array() else {
        push(items, "list_type", String::from(MSG_LIST_TYPE), loc, input);
        return None;
    };
    let mut validated = Vec::with_capacity(list.len());
    for (index, item) in list.iter().enumerate() {
        loc.push(LocSegment::Index(index));
        let result = validate_value(item, elem, strict, registry, loc, items);
        loc.pop();
        validated.push(result?);
    }
    Some(Value::Array(validated))
}

fn validate_dict(
    input: &Value,
    key_ty: &FieldType,
    value_ty: &FieldType,
    strict: bool,
    registry: &Registry,
    loc: &mut Vec<LocSegment>,
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    let Some(object) = input.as_object() else {
        push(items, "dict_type", String::from(MSG_DICT_TYPE), loc, input);
        return None;
    };
    let mut validated = Map::new();
    for (key, value) in object {
        loc.push(LocSegment::Key(key.clone()));
        let key_result = validate_value(
            &Value::String(key.clone()),
            key_ty,
            strict,
            registry,
            loc,
            items,
        );
        let value_result = validate_value(value, value_ty, strict, registry, loc, items);
        loc.pop();
        let Some(key_result) = key_result else {
            continue;
        };
        let Some(value_result) = value_result else {
            continue;
        };
        validated.insert(key_result.to_string(), value_result);
    }
    Some(Value::Object(validated))
}

fn validate_union(
    input: &Value,
    options: &[FieldType],
    strict: bool,
    registry: &Registry,
    loc: &mut Vec<LocSegment>,
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    if strict {
        for option in options {
            if crate::field::type_matches_strict(input, option, registry) {
                return validate_value(input, option, strict, registry, loc, items);
            }
        }
    } else {
        for option in options {
            let mut probe = Vec::new();
            if validate_value(input, option, strict, registry, loc, &mut probe).is_some() {
                return validate_value(input, option, strict, registry, loc, items);
            }
        }
    }
    let expected = options
        .iter()
        .map(describe_expected)
        .collect::<Vec<_>>()
        .join(" or ");
    push(
        items,
        "union_type",
        format!("Input should be {expected}"),
        loc,
        input,
    );
    None
}

/// Applies constraints to a validated value.
pub fn apply_constraints(
    value: &Value,
    constraints: &[Constraint],
    loc: &[LocSegment],
    items: &mut Vec<error::ErrorItem>,
) -> Option<Value> {
    for constraint in constraints {
        match constraint {
            Constraint::Ge(bound) => {
                if let Some(number) = as_f64(value)
                    && number < *bound
                {
                    push(
                        items,
                        "greater_than_equal",
                        format!("Input should be greater than or equal to {bound}"),
                        loc,
                        value,
                    );
                    return None;
                }
            }
            Constraint::Le(bound) => {
                if let Some(number) = as_f64(value)
                    && number > *bound
                {
                    push(
                        items,
                        "less_than_equal",
                        format!("Input should be less than or equal to {bound}"),
                        loc,
                        value,
                    );
                    return None;
                }
            }
            Constraint::Gt(bound) => {
                if let Some(number) = as_f64(value)
                    && number <= *bound
                {
                    push(
                        items,
                        "greater_than",
                        format!("Input should be greater than {bound}"),
                        loc,
                        value,
                    );
                    return None;
                }
            }
            Constraint::Lt(bound) => {
                if let Some(number) = as_f64(value)
                    && number >= *bound
                {
                    push(
                        items,
                        "less_than",
                        format!("Input should be less than {bound}"),
                        loc,
                        value,
                    );
                    return None;
                }
            }
            Constraint::MultipleOf(factor) => {
                if let Some(number) = as_f64(value) {
                    let quotient = number / factor;
                    let remainder = (quotient - quotient.round()).abs();
                    if remainder > 1e-9 {
                        push(
                            items,
                            "multiple_of",
                            format!("Input should be a multiple of {factor}"),
                            loc,
                            value,
                        );
                        return None;
                    }
                }
            }
            Constraint::MinLength(minimum) => match length_of(value) {
                Some(length) => {
                    if length < *minimum {
                        let noun = length_noun(value);
                        push(
                            items,
                            sequence_error_kind(value, true),
                            format!(
                                "{} should have at least {minimum} characters",
                                capital(noun)
                            ),
                            loc,
                            value,
                        );
                        return None;
                    }
                }
                None => {
                    push(
                        items,
                        "length_type",
                        String::from("Length is not supported for this input"),
                        loc,
                        value,
                    );
                    return None;
                }
            },
            Constraint::MaxLength(maximum) => match length_of(value) {
                Some(length) => {
                    if length > *maximum {
                        let noun = length_noun(value);
                        push(
                            items,
                            sequence_error_kind(value, false),
                            format!("{} should have at most {maximum} characters", capital(noun)),
                            loc,
                            value,
                        );
                        return None;
                    }
                }
                None => {
                    push(
                        items,
                        "length_type",
                        String::from("Length is not supported for this input"),
                        loc,
                        value,
                    );
                    return None;
                }
            },
            Constraint::Pattern(pattern) => {
                if let Some(text) = value.as_str()
                    && !crate::pattern::matches(text, pattern)
                {
                    push(
                        items,
                        "string_pattern_mismatch",
                        format!("String should match pattern '{pattern}'"),
                        loc,
                        value,
                    );
                    return None;
                }
            }
        }
    }
    Some(value.clone())
}

fn length_of(value: &Value) -> Option<usize> {
    match value {
        Value::String(text) => Some(text.chars().count()),
        Value::Array(list) => Some(list.len()),
        _ => None,
    }
}

fn length_noun(value: &Value) -> &'static str {
    match value {
        Value::String(_) => "string",
        _ => "sequence",
    }
}

fn sequence_error_kind(value: &Value, too_short: bool) -> &'static str {
    match value {
        Value::String(_) => {
            if too_short {
                "string_too_short"
            } else {
                "string_too_long"
            }
        }
        _ => {
            if too_short {
                "too_short"
            } else {
                "too_long"
            }
        }
    }
}

fn capital(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    }
}
