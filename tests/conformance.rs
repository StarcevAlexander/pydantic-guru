use pydantic_guru::{Extra, Field, FieldType, Model, Registry};
use serde_json::Value;

fn user_fields() -> Vec<Field> {
    vec![
        Field::str_field("name"),
        Field::int_field("age"),
        Field::bool_field("active"),
        Field::new(
            "role",
            FieldType::literal(vec![serde_json::json!("admin"), serde_json::json!("user")]),
        ),
        Field::optional_field("email", FieldType::Str).default(Value::Null),
        Field::list_field("tags", FieldType::Str).default(serde_json::json!([])),
        Field::optional_field("nickname", FieldType::Str).alias("nick"),
    ]
}

fn model_with_fields(name: &str, fields: Vec<Field>) -> Model {
    let mut model = Model::new(name);
    for field in fields {
        model = model.field(field);
    }
    model
}

fn build_registry() -> Registry {
    let mut registry = Registry::new();
    let user = model_with_fields("User", user_fields());
    registry.insert(String::from("User"), user.clone());
    registry.insert(
        String::from("StrictUser"),
        model_with_fields("StrictUser", user_fields()).strict(true),
    );
    registry.insert(
        String::from("ForbidUser"),
        model_with_fields("ForbidUser", user_fields()).extra(Extra::Forbid),
    );
    registry.insert(
        String::from("AllowUser"),
        model_with_fields("AllowUser", user_fields()).extra(Extra::Allow),
    );
    registry.insert(
        String::from("Bounded"),
        Model::new("Bounded")
            .field(Field::int_field("n").ge(0.0).le(100.0))
            .field(Field::int_field("m").gt(5.0).lt(10.0))
            .field(
                Field::float_field("step")
                    .multiple_of(0.5)
                    .default(serde_json::json!(0.5)),
            )
            .field(Field::str_field("s").min_length(2).max_length(5))
            .field(
                Field::str_field("pat")
                    .pattern(r"^\d+$")
                    .default(serde_json::json!("1")),
            ),
    );
    registry.insert(
        String::from("Nested"),
        Model::new("Nested")
            .field(Field::model_field("user", "User"))
            .field(
                Field::list_field("users", FieldType::model("User")).default(serde_json::json!([])),
            ),
    );
    registry
}

fn canonical(value: &Value) -> String {
    serde_json::to_string(value).unwrap()
}

#[test]
fn conformance_with_pydantic_2() {
    let raw = include_str!("conformance.json");
    let cases: Vec<Value> = serde_json::from_str(raw).unwrap();
    let registry = build_registry();
    let mut failures = 0;
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let model_name = case["model"].as_str().unwrap();
        let input = &case["input"];
        let expected = &case["result"];
        let model = registry.get(model_name).expect("model registered");
        let outcome = model.validate_with(input, &registry);
        match (&outcome, expected["ok"].as_bool().unwrap()) {
            (Ok(actual), true) => {
                let expected_dump = &expected["dump"];
                if canonical(actual) != canonical(expected_dump) {
                    failures += 1;
                    println!(
                        "{name}: dump differs\n  expected {expected_dump}\n  actual   {actual}"
                    );
                }
            }
            (Err(actual), false) => {
                let expected_errors = expected["errors"].as_array().unwrap();
                if actual.items.len() != expected_errors.len() {
                    failures += 1;
                    println!(
                        "{name}: {} errors vs expected {}",
                        actual.items.len(),
                        expected_errors.len()
                    );
                    for item in &actual.items {
                        println!("  mine: {} @ {:?} :: {}", item.kind, item.loc, item.message);
                    }
                    continue;
                }
                for (mine, expected_error) in actual.items.iter().zip(expected_errors) {
                    let expected_loc: Vec<String> = expected_error["loc"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|segment| segment.as_str().unwrap().to_string())
                        .collect();
                    let my_loc: Vec<String> =
                        mine.loc.iter().map(|segment| segment.to_string()).collect();
                    let kind_matches = mine.kind == expected_error["type"].as_str().unwrap();
                    let loc_matches = my_loc == expected_loc;
                    let message_matches = mine.message == expected_error["msg"].as_str().unwrap();
                    let input_matches = match expected_error.get("input") {
                        Some(expected_input) => canonical(&mine.input) == canonical(expected_input),
                        None => true,
                    };
                    if !(kind_matches && loc_matches && message_matches && input_matches) {
                        failures += 1;
                        println!(
                            "{name}: expected {} @ {:?} :: {}\n  mine    {} @ {:?} :: {} :: input {}",
                            expected_error["type"],
                            expected_loc,
                            expected_error["msg"],
                            mine.kind,
                            my_loc,
                            mine.message,
                            canonical(&mine.input)
                        );
                    }
                }
            }
            (outcome, expected_ok) => {
                failures += 1;
                println!(
                    "{name}: outcome {} but expected ok={expected_ok}",
                    match outcome {
                        Ok(value) => canonical(value),
                        Err(error) => error.title(),
                    }
                );
            }
        }
    }
    println!(
        "pydantic conformance: {} cases, {} failures",
        cases.len(),
        failures
    );
    assert_eq!(failures, 0, "divergences from pydantic 2.12");
}
