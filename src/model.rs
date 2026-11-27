use serde_json::{Map, Value};

pub struct Model {
    pub name: String,
    pub fields: Vec<crate::field::Field>,
    pub extra: Extra,
    pub strict: bool,
    pub validators: Vec<Validator>,
    pub model_validators: Vec<Validator>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extra {
    Ignore,
    Forbid,
    Allow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidatorMode {
    Before,
    After,
}

pub type ValidatorCheck = std::sync::Arc<dyn Fn(&[Value]) -> Result<(), String> + Send + Sync>;

#[derive(Clone)]
pub struct Validator {
    pub name: String,
    pub fields: Vec<String>,
    pub mode: ValidatorMode,
    pub check: ValidatorCheck,
}

impl std::fmt::Debug for Validator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Validator")
            .field("name", &self.name)
            .field("fields", &self.fields)
            .field("mode", &self.mode)
            .finish()
    }
}

pub type Registry = BTreeMap<String, Model>;

use std::collections::BTreeMap;

pub fn json_object<'a, I: IntoIterator<Item = (&'a str, Value)>>(entries: I) -> Value {
    let mut map = Map::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

impl Model {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fields: Vec::new(),
            extra: Extra::Ignore,
            strict: false,
            validators: Vec::new(),
            model_validators: Vec::new(),
        }
    }

    pub fn field(mut self, field: crate::field::Field) -> Self {
        self.fields.push(field);
        self
    }

    pub fn extra(mut self, extra: Extra) -> Self {
        self.extra = extra;
        self
    }

    pub fn strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }

    pub fn validator<F>(mut self, name: impl Into<String>, fields: &[&str], check: F) -> Self
    where
        F: Fn(&[Value]) -> Result<(), String> + Send + Sync + 'static,
    {
        self.validators.push(Validator {
            name: name.into(),
            fields: fields.iter().map(|field| (*field).to_string()).collect(),
            mode: ValidatorMode::After,
            check: std::sync::Arc::new(check),
        });
        self
    }

    pub fn model_validator<F>(mut self, name: impl Into<String>, check: F) -> Self
    where
        F: Fn(&Value) -> Result<(), String> + Send + Sync + 'static,
    {
        let wrapped: ValidatorCheck = std::sync::Arc::new(move |values: &[Value]| {
            let first = values.first().cloned().unwrap_or(Value::Null);
            check(&first)
        });
        self.model_validators.push(Validator {
            name: name.into(),
            fields: Vec::new(),
            mode: ValidatorMode::After,
            check: wrapped,
        });
        self
    }

    pub fn validate(&self, input: &Value) -> Result<Value, crate::error::ValidationError> {
        let mut registry = Registry::new();
        registry.insert(self.name.clone(), self.clone());
        self.validate_in(input, &registry)
    }

    pub fn validate_with(
        &self,
        input: &Value,
        registry: &Registry,
    ) -> Result<Value, crate::error::ValidationError> {
        let mut items: Vec<crate::error::ErrorItem> = Vec::new();
        let result = self.validate_object(input, registry, &mut items, &mut Vec::new());
        if items.is_empty() {
            Ok(result)
        } else {
            Err(crate::error::ValidationError {
                model: self.name.clone(),
                items,
            })
        }
    }

    pub fn validate_in(
        &self,
        input: &Value,
        registry: &Registry,
    ) -> Result<Value, crate::error::ValidationError> {
        let mut items: Vec<crate::error::ErrorItem> = Vec::new();
        let result = self.validate_object(input, registry, &mut items, &mut Vec::new());
        if items.is_empty() {
            Ok(result)
        } else {
            Err(crate::error::ValidationError {
                model: self.name.clone(),
                items,
            })
        }
    }

    pub(crate) fn validate_in_collect(
        &self,
        input: &Value,
        registry: &Registry,
        items: &mut Vec<crate::error::ErrorItem>,
        prefix: &mut [crate::error::LocSegment],
    ) -> Option<Value> {
        let result = self.validate_object(input, registry, items, prefix);
        if items.is_empty() { Some(result) } else { None }
    }

    fn validate_object(
        &self,
        input: &Value,
        registry: &Registry,
        items: &mut Vec<crate::error::ErrorItem>,
        prefix: &mut [crate::error::LocSegment],
    ) -> Value {
        let Some(object) = input.as_object() else {
            let message = format!("{}{}", crate::error::MSG_MODEL_TYPE_PREFIX, self.name);
            items.push(crate::error::error(
                "model_type",
                message,
                prefix.to_vec(),
                input,
            ));
            return Value::Object(Map::new());
        };

        let mut output = Map::new();
        let mut consumed: Map<String, Value> = Map::new();

        for field in &self.fields {
            let input_key = field.input_name().to_string();
            let raw = object.get(&input_key);
            let mut loc = prefix.to_vec();
            loc.push(crate::error::LocSegment::Key(input_key.clone()));

            let provided = match raw {
                Some(value) => value.clone(),
                None => match &field.default {
                    crate::field::DefaultSource::Value(value) => {
                        output.insert(field.name.clone(), value.clone());
                        consumed.insert(input_key.clone(), Value::Bool(true));
                        consumed.insert(field.name.clone(), Value::Bool(true));
                        continue;
                    }
                    crate::field::DefaultSource::Required => {
                        items.push(crate::error::error(
                            "missing",
                            crate::error::MSG_MISSING,
                            loc,
                            input,
                        ));
                        continue;
                    }
                },
            };
            consumed.insert(input_key.clone(), Value::Bool(true));
            consumed.insert(field.name.clone(), Value::Bool(true));

            let effective = match &field.ty {
                crate::field::FieldType::Optional(inner) => {
                    if provided.is_null()
                        && !matches!(inner.as_ref(), crate::field::FieldType::Literal(_))
                    {
                        output.insert(field.name.clone(), Value::Null);
                        continue;
                    }
                    inner.as_ref()
                }
                other => other,
            };

            let validated = crate::validate::validate_value(
                &provided.clone(),
                effective,
                self.strict,
                registry,
                &mut loc,
                items,
            );
            if validated.is_none() {
                continue;
            }
            let constrained = crate::validate::apply_constraints(
                &validated.unwrap(),
                &field.constraints,
                &loc,
                items,
            );
            let Some(constrained) = constrained else {
                continue;
            };
            let mut value = constrained;
            if let Some(result) = self.run_field_validators(field, &value, &loc, items) {
                value = result;
            }
            output.insert(field.name.clone(), value);
        }

        match self.extra {
            Extra::Forbid => {
                for key in object.keys() {
                    if !consumed.contains_key(key) {
                        let mut loc = prefix.to_vec();
                        loc.push(crate::error::LocSegment::Key(key.clone()));
                        items.push(crate::error::error(
                            "extra_forbidden",
                            crate::error::MSG_EXTRA_FORBIDDEN,
                            loc,
                            object.get(key).unwrap_or(&Value::Null),
                        ));
                    }
                }
            }
            Extra::Allow => {
                for (key, value) in object {
                    if !consumed.contains_key(key) {
                        output.insert(key.clone(), value.clone());
                    }
                }
            }
            Extra::Ignore => {}
        }

        for validator in &self.model_validators {
            let whole = Value::Object(output.clone());
            if let Err(message) = (validator.check)(std::slice::from_ref(&whole)) {
                items.push(crate::error::error(
                    "value_error",
                    message,
                    prefix.to_vec(),
                    &whole,
                ));
            }
        }

        Value::Object(output)
    }

    fn run_field_validators(
        &self,
        field: &crate::field::Field,
        value: &Value,
        loc: &[crate::error::LocSegment],
        items: &mut Vec<crate::error::ErrorItem>,
    ) -> Option<Value> {
        for validator in &self.validators {
            if validator.fields.contains(&field.name)
                && let Err(message) = (validator.check)(std::slice::from_ref(value))
            {
                items.push(crate::error::error(
                    "value_error",
                    message,
                    loc.to_vec(),
                    value,
                ));
                return None;
            }
        }
        Some(value.clone())
    }

    pub fn json_schema(&self) -> Value {
        let mut registry = Registry::new();
        registry.insert(self.name.clone(), self.clone());
        self.json_schema_in(&registry)
    }

    pub fn json_schema_in(&self, registry: &Registry) -> Value {
        let mut definitions: Map<String, Value> = Map::new();
        let mut pending: Vec<String> = vec![self.name.clone()];
        let mut seen: std::collections::BTreeSet<String> =
            std::collections::BTreeSet::from([self.name.clone()]);
        while let Some(name) = pending.pop() {
            let Some(model) = registry.get(&name) else {
                continue;
            };
            definitions.insert(
                name.clone(),
                model.schema_properties(&mut pending, &mut seen),
            );
        }
        let mut schema = self.schema_properties(&mut pending, &mut seen);
        let object = schema.as_object_mut().unwrap();
        object.insert(String::from("$defs"), Value::Object(definitions));
        schema
    }

    fn schema_properties(
        &self,
        pending: &mut Vec<String>,
        seen: &mut std::collections::BTreeSet<String>,
    ) -> Value {
        let mut properties = Map::new();
        let mut required = Vec::new();
        for field in &self.fields {
            let mut field_schema = crate::field::schema_for_type(&field.ty);
            if let crate::field::FieldType::ModelRef(name) = &field.ty
                && seen.insert(name.clone())
            {
                pending.push(name.clone());
            }
            if let Some(description) = &field.description {
                field_schema.as_object_mut().unwrap().insert(
                    String::from("description"),
                    Value::String(description.clone()),
                );
            }
            properties.insert(field.name.clone(), field_schema);
            if matches!(field.default, crate::field::DefaultSource::Required) {
                required.push(Value::String(field.name.clone()));
            }
        }
        let mut schema = crate::model::json_object([
            ("type", Value::String(String::from("object"))),
            ("title", Value::String(self.name.clone())),
            ("properties", Value::Object(properties)),
        ]);
        if !required.is_empty() {
            schema
                .as_object_mut()
                .unwrap()
                .insert(String::from("required"), Value::Array(required));
        }
        schema
    }
}

impl Clone for Model {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            fields: self.fields.clone(),
            extra: self.extra,
            strict: self.strict,
            validators: self.validators.clone(),
            model_validators: self.model_validators.clone(),
        }
    }
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Model")
            .field("name", &self.name)
            .field("fields", &self.fields)
            .field("extra", &self.extra)
            .field("strict", &self.strict)
            .finish()
    }
}
