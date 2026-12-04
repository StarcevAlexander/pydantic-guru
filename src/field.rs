use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
/// The declared type of a field.
pub enum FieldType {
    /// Any JSON value.
    Any,
    /// A string.
    Str,
    /// An integer.
    Int,
    /// A number.
    Float,
    /// A boolean.
    Bool,
    /// A list of elements.
    List(Box<FieldType>),
    /// A map with key and value types.
    Dict(Box<FieldType>, Box<FieldType>),
    /// Absent or the inner type.
    Optional(Box<FieldType>),
    /// First matching alternative.
    Union(Vec<FieldType>),
    /// One of the literal values.
    Literal(Vec<Value>),
    /// A reference to another model.
    ModelRef(String),
    /// Self-reference for recursive models.
    Recursive,
}

impl FieldType {
    /// A list of the element type.
    pub fn list(elem: FieldType) -> FieldType {
        FieldType::List(Box::new(elem))
    }

    /// A map with key and value types.
    pub fn dict(key: FieldType, value: FieldType) -> FieldType {
        FieldType::Dict(Box::new(key), Box::new(value))
    }

    /// Optional inner type.
    pub fn optional(inner: FieldType) -> FieldType {
        FieldType::Optional(Box::new(inner))
    }

    /// Union of alternatives.
    pub fn union(types: Vec<FieldType>) -> FieldType {
        FieldType::Union(types)
    }

    /// Literal value set.
    pub fn literal(values: Vec<Value>) -> FieldType {
        FieldType::Literal(values)
    }

    /// A model reference by name.
    pub fn model(name: impl Into<String>) -> FieldType {
        FieldType::ModelRef(name.into())
    }
}

/// A value constraint.
#[derive(Debug, Clone, PartialEq)]
pub enum Constraint {
    /// Greater or equal.
    Ge(f64),
    /// Less or equal.
    Le(f64),
    /// Strictly greater.
    Gt(f64),
    /// Strictly less.
    Lt(f64),
    /// Multiple of the factor.
    MultipleOf(f64),
    /// Minimum string/list length.
    MinLength(usize),
    /// Maximum string/list length.
    MaxLength(usize),
    /// Wildcard pattern the string must match.
    Pattern(String),
}

/// Whether a field is required or has a default.
#[derive(Debug, Clone, PartialEq)]
pub enum DefaultSource {
    /// The field must be present.
    Required,
    /// The field falls back to this value.
    Value(Value),
}

/// One model field with type, default and constraints.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// The field name.
    pub name: String,
    /// The accepted input name.
    pub alias: Option<String>,
    /// The declared type.
    pub ty: FieldType,
    /// Required or default value.
    pub default: DefaultSource,
    /// Applied constraints.
    pub constraints: Vec<Constraint>,
    /// Schema description.
    pub description: Option<String>,
}

impl Field {
    /// A required field of the given type.
    pub fn new(name: impl Into<String>, ty: FieldType) -> Self {
        Self {
            name: name.into(),
            alias: None,
            ty,
            default: DefaultSource::Required,
            constraints: Vec::new(),
            description: None,
        }
    }

    /// A required string field.
    pub fn str_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Str)
    }

    /// A required integer field.
    pub fn int_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Int)
    }

    /// A required float field.
    pub fn float_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Float)
    }

    /// A required boolean field.
    pub fn bool_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Bool)
    }

    /// A required any-value field.
    pub fn any_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Any)
    }

    /// A required list field.
    pub fn list_field(name: impl Into<String>, elem: FieldType) -> Self {
        Self::new(name, FieldType::list(elem))
    }

    /// An optional field.
    pub fn optional_field(name: impl Into<String>, inner: FieldType) -> Self {
        Self::new(name, FieldType::optional(inner))
    }

    /// A nested model field.
    pub fn model_field(name: impl Into<String>, model: impl Into<String>) -> Self {
        Self::new(name, FieldType::model(model))
    }

    /// Accepts the input under an alias.
    pub fn alias(mut self, alias: impl Into<String>) -> Self {
        self.alias = Some(alias.into());
        self
    }

    /// Provides a default value.
    pub fn default(mut self, value: Value) -> Self {
        self.default = DefaultSource::Value(value);
        self
    }

    /// Sets the schema description.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Adds a greater-or-equal bound.
    pub fn ge(mut self, bound: f64) -> Self {
        self.constraints.push(Constraint::Ge(bound));
        self
    }

    /// Adds a less-or-equal bound.
    pub fn le(mut self, bound: f64) -> Self {
        self.constraints.push(Constraint::Le(bound));
        self
    }

    /// Adds a strictly-greater bound.
    pub fn gt(mut self, bound: f64) -> Self {
        self.constraints.push(Constraint::Gt(bound));
        self
    }

    /// Adds a strictly-less bound.
    pub fn lt(mut self, bound: f64) -> Self {
        self.constraints.push(Constraint::Lt(bound));
        self
    }

    /// Requires a multiple of the factor.
    pub fn multiple_of(mut self, factor: f64) -> Self {
        self.constraints.push(Constraint::MultipleOf(factor));
        self
    }

    /// Adds a minimum length.
    pub fn min_length(mut self, length: usize) -> Self {
        self.constraints.push(Constraint::MinLength(length));
        self
    }

    /// Adds a maximum length.
    pub fn max_length(mut self, length: usize) -> Self {
        self.constraints.push(Constraint::MaxLength(length));
        self
    }

    /// Adds a wildcard pattern.
    pub fn pattern(mut self, pattern: impl Into<String>) -> Self {
        self.constraints.push(Constraint::Pattern(pattern.into()));
        self
    }

    /// The name expected in the input (alias or name).
    pub fn input_name(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.name)
    }
}

pub(crate) fn type_matches_strict(
    value: &Value,
    ty: &FieldType,
    registry: &crate::model::Registry,
) -> bool {
    match ty {
        FieldType::Any => true,
        FieldType::Str => value.is_string(),
        FieldType::Int => matches!(value, Value::Number(n) if n.is_i64() || n.is_u64()),
        FieldType::Float => value.is_number(),
        FieldType::Bool => value.is_boolean(),
        FieldType::List(elem) => value
            .as_array()
            .map(|list| {
                list.iter()
                    .all(|item| type_matches_strict(item, elem, registry))
            })
            .unwrap_or(false),
        FieldType::Dict(key, val) => value
            .as_object()
            .map(|map| {
                map.keys()
                    .all(|k| type_matches_strict(&Value::String(k.clone()), key, registry))
                    && map.values().all(|v| type_matches_strict(v, val, registry))
            })
            .unwrap_or(false),
        FieldType::Optional(inner) => {
            value.is_null() || type_matches_strict(value, inner, registry)
        }
        FieldType::Union(options) => options
            .iter()
            .any(|option| type_matches_strict(value, option, registry)),
        FieldType::Literal(values) => values.contains(value),
        FieldType::ModelRef(name) => registry
            .get(name)
            .map(|_model| value.is_object())
            .unwrap_or(false),
        FieldType::Recursive => value.is_object(),
    }
}

pub(crate) fn describe_expected(ty: &FieldType) -> String {
    match ty {
        FieldType::Any => String::from("any"),
        FieldType::Str => String::from("a valid string"),
        FieldType::Int => String::from("a valid integer"),
        FieldType::Float => String::from("a valid number"),
        FieldType::Bool => String::from("a valid boolean"),
        FieldType::List(elem) => format!("a valid list ({})", describe_expected(elem)),
        FieldType::Dict(key, val) => format!(
            "a valid dictionary ({}, {})",
            describe_expected(key),
            describe_expected(val)
        ),
        FieldType::Optional(inner) => describe_expected(inner),
        FieldType::Union(options) => options
            .iter()
            .map(describe_expected)
            .collect::<Vec<_>>()
            .join(" or "),
        FieldType::Literal(values) => {
            let rendered: Vec<String> = values.iter().map(|value| value.to_string()).collect();
            format!("literal [{}]", rendered.join(", "))
        }
        FieldType::ModelRef(name) => format!("a valid dictionary or instance of {name}"),
        FieldType::Recursive => String::from("a valid dictionary"),
    }
}

pub(crate) fn schema_for_type(ty: &FieldType) -> Value {
    match ty {
        FieldType::Any => Value::Object(serde_json::Map::new()),
        FieldType::Str => {
            crate::model::json_object([("type", Value::String(String::from("string")))])
        }
        FieldType::Int => {
            let mut schema =
                crate::model::json_object([("type", Value::String(String::from("integer")))]);
            schema
                .as_object_mut()
                .unwrap()
                .insert(String::from("exclusiveMaximum"), Value::Bool(false));
            schema
        }
        FieldType::Float => {
            crate::model::json_object([("type", Value::String(String::from("number")))])
        }
        FieldType::Bool => {
            crate::model::json_object([("type", Value::String(String::from("boolean")))])
        }
        FieldType::List(elem) => {
            let mut schema =
                crate::model::json_object([("type", Value::String(String::from("array")))]);
            schema
                .as_object_mut()
                .unwrap()
                .insert(String::from("items"), schema_for_type(elem));
            schema
        }
        FieldType::Dict(key, val) => {
            let mut schema =
                crate::model::json_object([("type", Value::String(String::from("object")))]);
            let object = schema.as_object_mut().unwrap();
            object.insert(String::from("additionalProperties"), schema_for_type(val));
            object.insert(String::from("propertyNames"), schema_for_type(key));
            schema
        }
        FieldType::Optional(inner) => schema_for_type(inner),
        FieldType::Union(options) => {
            let schemas: Vec<Value> = options.iter().map(schema_for_type).collect();
            crate::model::json_object([("anyOf", Value::Array(schemas))])
        }
        FieldType::Literal(values) => {
            crate::model::json_object([("enum", Value::Array(values.clone()))])
        }
        FieldType::ModelRef(name) => {
            crate::model::json_object([("$ref", Value::String(format!("#/$defs/{name}")))])
        }
        FieldType::Recursive => {
            crate::model::json_object([("$ref", Value::String(String::from("#")))])
        }
    }
}
