use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
/// One validation failure.
pub struct ErrorItem {
    /// The pydantic-style error kind.
    pub kind: String,
    /// The location path inside the input.
    pub loc: Vec<LocSegment>,
    /// The human-readable message.
    pub message: String,
    /// The offending input value.
    pub input: Value,
}

#[derive(Debug, Clone, PartialEq)]
/// One step of an error location.
pub enum LocSegment {
    /// An object key step.
    Key(String),
    /// An array index step.
    Index(usize),
}

impl std::fmt::Display for LocSegment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LocSegment::Key(key) => write!(f, "{key}"),
            LocSegment::Index(index) => write!(f, "{index}"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
/// All failures of one validation run.
pub struct ValidationError {
    /// The model that failed.
    pub model: String,
    /// The individual failures.
    pub items: Vec<ErrorItem>,
}

impl ValidationError {
    /// Number of failures.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether validation passed.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The failures.
    pub fn errors(&self) -> &[ErrorItem] {
        &self.items
    }

    /// The pydantic-style summary line.
    pub fn title(&self) -> String {
        let count = self.items.len();
        let noun = if count == 1 {
            "validation error"
        } else {
            "validation errors"
        };
        format!("{count} {noun} for {}", self.model)
    }
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "{}", self.title())?;
        for item in &self.items {
            let loc = if item.loc.is_empty() {
                String::new()
            } else {
                let segments: Vec<String> = item.loc.iter().map(LocSegment::to_string).collect();
                segments.join(".")
            };
            if loc.is_empty() {
                writeln!(f, "  Input {item}")?;
            } else {
                writeln!(f, "  {loc}")?;
                writeln!(f, "    Input {item}")?;
            }
        }
        Ok(())
    }
}

impl std::fmt::Display for ErrorItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let input = abbreviate(&self.input);
        write!(
            f,
            "{} [type={}, input_value={}, input_type={}]",
            self.message,
            self.kind,
            input,
            json_type_name(&self.input)
        )
    }
}

impl std::error::Error for ValidationError {}

fn json_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "none",
        Value::Bool(_) => "bool",
        Value::Number(number) => {
            if number.is_i64() || number.is_u64() {
                "int"
            } else {
                "float"
            }
        }
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

fn abbreviate(value: &Value) -> String {
    let raw = match value {
        Value::String(text) => format!("'{text}'"),
        other => other.to_string(),
    };
    let mut truncated: String = raw.chars().take(60).collect();
    if raw.chars().count() > 60 {
        truncated.push_str("...");
    }
    truncated
}

/// Builds one error item.
pub fn error(
    kind: &str,
    message: impl Into<String>,
    loc: Vec<LocSegment>,
    input: &Value,
) -> ErrorItem {
    ErrorItem {
        kind: kind.to_string(),
        loc,
        message: message.into(),
        input: input.clone(),
    }
}

/// Missing required field message.
pub const MSG_MISSING: &str = "Field required";
/// Forbidden extra input message.
pub const MSG_EXTRA_FORBIDDEN: &str = "Extra inputs are not permitted";
/// Wrong integer type message.
pub const MSG_INT_TYPE: &str = "Input should be a valid integer";
/// Unparseable integer message.
pub const MSG_INT_PARSING: &str =
    "Input should be a valid integer, unable to parse string as an integer";
/// Wrong string type message.
pub const MSG_STRING_TYPE: &str = "Input should be a valid string";
/// Wrong float type message.
pub const MSG_FLOAT_TYPE: &str = "Input should be a valid number";
/// Unparseable float message.
pub const MSG_FLOAT_PARSING: &str = "Unable to parse input as a valid number";
/// Uninterpretable boolean message.
pub const MSG_BOOL_TYPE: &str = "Input should be a valid boolean, unable to interpret input";
/// Wrong list type message.
pub const MSG_LIST_TYPE: &str = "Input should be a valid list";
/// Wrong dictionary type message.
pub const MSG_DICT_TYPE: &str = "Input should be a valid dictionary";
/// Prefix of the model-type message.
pub const MSG_MODEL_TYPE_PREFIX: &str = "Input should be a valid dictionary or instance of ";
