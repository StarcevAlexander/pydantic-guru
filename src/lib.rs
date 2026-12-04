#![deny(missing_docs)]

//! Pydantic-style validation over serde_json::Value: typed fields
//! with constraints and defaults, model and field validators
//! (before/after), strict/extra policies, recursive model refs and
//! JSON-Schema export, with typed error lists carrying locations.

/// Error items, locations and the validation error aggregate.
pub mod error;
/// Field types, constraints and the field builder.
pub mod field;
/// Models, validators and JSON-Schema export.
pub mod model;
/// Wildcard pattern matching for pattern constraints.
pub mod pattern;
/// The core recursive value validator.
pub mod validate;

pub use error::{ErrorItem, LocSegment, ValidationError};
pub use field::{Constraint, DefaultSource, Field, FieldType};
pub use model::{Extra, Model, Registry, Validator, ValidatorMode};
pub use validate::{apply_constraints, validate_value};
