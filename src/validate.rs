//! Rules that a specification states in words.

use std::fmt;

/// Checks a value against the rules that its type cannot express.
///
/// Call this for data from the other side, and in tests for data you create yourself.
pub trait Validate {
    /// Finds every rule that the value breaks.
    ///
    /// # Errors
    ///
    /// Returns all violations together.
    fn validate(&self) -> Result<(), ValidationError>;
}

/// One broken rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// Where it is, for example `files[1].file_name`.
    pub path: String,
    /// What is wrong. This text never contains data from the request.
    pub problem: &'static str,
}

/// All broken rules of a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    /// At least one violation.
    pub violations: Vec<Violation>,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, Violation { path, problem }) in self.violations.iter().enumerate() {
            let separator = if index == 0 { "" } else { "; " };
            write!(f, "{separator}{path}: {problem}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationError {}

/// Collects violations.
#[derive(Default)]
pub(crate) struct Check(Vec<Violation>);

impl Check {
    pub(crate) fn that(&mut self, valid: bool, path: impl Into<String>, problem: &'static str) {
        if !valid {
            self.0.push(Violation {
                path: path.into(),
                problem,
            });
        }
    }

    pub(crate) fn not_empty(&mut self, text: &str, path: impl Into<String>) {
        self.that(!text.trim().is_empty(), path, "must not be empty");
    }

    pub(crate) fn finish(self) -> Result<(), ValidationError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(ValidationError { violations: self.0 })
        }
    }
}
