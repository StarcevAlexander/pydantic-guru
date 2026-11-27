use pydantic_guru::{Extra, Field, FieldType, Model};
use serde_json::{Value, json};

fn user_model() -> Model {
    Model::new("User")
        .field(Field::str_field("name").min_length(2))
        .field(Field::int_field("age").ge(0.0))
        .field(Field::str_field("email").default(json!("unknown")))
}

#[test]
fn validates_coerces_and_fills_defaults() {
    let model = user_model();
    let output = model
        .validate(&json!({"name": "Ann", "age": "30"}))
        .unwrap();
    assert_eq!(
        output,
        json!({"name": "Ann", "age": 30, "email": "unknown"})
    );
}

#[test]
fn errors_follow_pydantic_report_shape() {
    let model = user_model();
    let error = model
        .validate(&json!({"name": "A", "age": -5}))
        .unwrap_err();
    assert!(error.title().starts_with("2 validation errors for User"));
    let kinds: Vec<&str> = error
        .errors()
        .iter()
        .map(|item| item.kind.as_str())
        .collect();
    assert_eq!(kinds, ["string_too_short", "greater_than_equal"]);
    let _ = error.to_string();
}

#[test]
fn custom_validator_blocks_bad_values() {
    let model = Model::new("Sized")
        .field(Field::int_field("size").ge(0.0))
        .validator("size_even", &["size"], |values| {
            let value = values.first().cloned().unwrap_or(Value::Null);
            if value.as_i64().map(|n| n % 2 == 0).unwrap_or(false) {
                Ok(())
            } else {
                Err(String::from("size must be even"))
            }
        });
    model.validate(&json!({"size": 4})).unwrap();
    let error = model.validate(&json!({"size": 5})).unwrap_err();
    let error_item = error.errors().first().unwrap();
    assert_eq!(error_item.kind, "value_error");
    assert_eq!(error_item.message, "size must be even");
}

#[test]
fn nested_models_validate_through_registry() {
    let user = Model::new("User").field(Field::str_field("name"));
    let outer = Model::new("Outer")
        .field(Field::model_field("user", "User"))
        .field(Field::model_field("boss", "User").default(json!({"name": "ceo"})));
    let mut registry = pydantic_guru::Registry::new();
    registry.insert(String::from("User"), user);
    registry.insert(String::from("Outer"), outer);

    let output = registry["Outer"]
        .validate_with(&json!({"user": {"name": "Ann"}}), &registry)
        .unwrap();
    assert_eq!(
        output,
        json!({"user": {"name": "Ann"}, "boss": {"name": "ceo"}})
    );
}

#[test]
fn union_and_literal() {
    let model = Model::new("Flex").field(Field::new(
        "value",
        FieldType::union(vec![FieldType::Str, FieldType::Int]),
    ));
    model.validate(&json!({"value": "text"})).unwrap();
    model.validate(&json!({"value": 7})).unwrap();
    let error = model.validate(&json!({"value": true})).unwrap_err();
    assert_eq!(error.errors()[0].kind, "union_type");
}

#[test]
fn extra_policies() {
    let ignore = Model::new("Ignore").field(Field::str_field("name"));
    let output = ignore.validate(&json!({"name": "a", "junk": 1})).unwrap();
    assert_eq!(output, json!({"name": "a"}));

    let forbid = Model::new("Forbid")
        .extra(Extra::Forbid)
        .field(Field::str_field("name"));
    let error = forbid
        .validate(&json!({"name": "a", "junk": 1}))
        .unwrap_err();
    assert_eq!(error.errors()[0].kind, "extra_forbidden");
}

#[test]
fn strict_mode_rejects_coercion() {
    let lax = Model::new("Lax").field(Field::int_field("n"));
    lax.validate(&json!({"n": "5"})).unwrap();
    let strict = Model::new("Strict")
        .strict(true)
        .field(Field::int_field("n"));
    let error = strict.validate(&json!({"n": "5"})).unwrap_err();
    assert_eq!(error.errors()[0].kind, "int_type");
}

#[test]
fn json_schema_has_properties_and_refs() {
    let user = Model::new("User").field(Field::str_field("name"));
    let outer = Model::new("Outer")
        .field(Field::model_field("user", "User"))
        .field(Field::int_field("level").ge(1.0))
        .field(Field::optional_field("nick", FieldType::Str));
    let mut registry = pydantic_guru::Registry::new();
    registry.insert(String::from("User"), user);
    registry.insert(String::from("Outer"), outer);
    let schema = registry["Outer"].json_schema_in(&registry);
    assert_eq!(schema["type"], json!("object"));
    assert!(schema["$defs"]["User"].is_object());
    assert_eq!(schema["properties"]["user"]["$ref"], json!("#/$defs/User"));
    assert_eq!(schema["required"], json!(["user", "level", "nick"]));
}
