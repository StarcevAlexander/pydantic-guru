use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum FieldType {
    Any,
    Str,
    Int,
    Float,
    Bool,
    List(Box<FieldType>),
    Dict(Box<FieldType>, Box<FieldType>),
    Optional(Box<FieldType>),
    Union(Vec<FieldType>),
    Literal(Vec<Value>),
    ModelRef(String),
    Recursive,
}

impl FieldType {
    pub fn list(elem: FieldType) -> FieldType {
        FieldType::List(Box::new(elem))
    }

    pub fn dict(key: FieldType, value: FieldType) -> FieldType {
        FieldType::Dict(Box::new(key), Box::new(value))
    }

    pub fn optional(inner: FieldType) -> FieldType {
        FieldType::Optional(Box::new(inner))
    }

    pub fn union(types: Vec<FieldType>) -> FieldType {
        FieldType::Union(types)
    }

    pub fn literal(values: Vec<Value>) -> FieldType {
        FieldType::Literal(values)
    }

    pub fn model(name: impl Into<String>) -> FieldType {
        FieldType::ModelRef(name.into())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Constraint {
    Ge(f64),
    Le(f64),
    Gt(f64),
    Lt(f64),
    MultipleOf(f64),
    MinLength(usize),
    MaxLength(usize),
    Pattern(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum DefaultSource {
    Required,
    Value(Value),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub alias: Option<String>,
    pub ty: FieldType,
    pub default: DefaultSource,
    pub constraints: Vec<Constraint>,
    pub description: Option<String>,
}

impl Field {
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

    pub fn str_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Str)
    }

    pub fn int_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Int)
    }

    pub fn float_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Float)
    }

    pub fn bool_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Bool)
    }

    pub fn any_field(name: impl Into<String>) -> Self {
        Self::new(name, FieldType::Any)
    }

    pub fn list_field(name: impl Into<String>, elem: FieldType) -> Self {
        Self::new(name, FieldType::list(elem))
    }

    pub fn optional_field(name: impl Into<String>, inner: FieldType) -> Self {
        Self::new(name, FieldType::optional(inner))
    }

    pub fn model_field(name: impl Into<String>, model: impl Into<String>) -> Self {
        Self::new(name, FieldType::model(model))
    }

    pub fn alias(mut self, alias: impl Into<String>) -> Self {
        self.alias = Some(alias.into());
        self
    }

    pub fn default(mut self, value: Value) -> Self {
        self.default = DefaultSource::Value(value);
        self
    }

    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn ge(mut self, bound: f64) -> Self {
        self.constraints.push(Constraint::Ge(bound));
        self
    }

    pub fn le(mut self, bound: f64) -> Self {
        self.constraints.push(Constraint::Le(bound));
        self
    }

    pub fn gt(mut self, bound: f64) -> Self {
        self.constraints.push(Constraint::Gt(bound));
        self
    }

    pub fn lt(mut self, bound: f64) -> Self {
        self.constraints.push(Constraint::Lt(bound));
        self
    }

    pub fn multiple_of(mut self, factor: f64) -> Self {
        self.constraints.push(Constraint::MultipleOf(factor));
        self
    }

    pub fn min_length(mut self, length: usize) -> Self {
        self.constraints.push(Constraint::MinLength(length));
        self
    }

    pub fn max_length(mut self, length: usize) -> Self {
        self.constraints.push(Constraint::MaxLength(length));
        self
    }

    pub fn pattern(mut self, pattern: impl Into<String>) -> Self {
        self.constraints.push(Constraint::Pattern(pattern.into()));
        self
    }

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
