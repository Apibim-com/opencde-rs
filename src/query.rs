//! Query options of BCF API: `$filter`, `$orderby`, `$top` and `$skip`.
//!
//! BCF API uses a small part of [OData 4](https://www.odata.org/documentation/). This module accepts
//! that part and nothing else:
//!
//! - comparisons of a field with a text, a time or `null`;
//! - `labels/any(label: label eq 'Architecture')` for lists;
//! - `and`, `or`, `not` and parentheses.
//!
//! Only the fields listed in the specification are accepted, and only with operators that make sense
//! for them. The input is limited in length, depth and number of conditions, so a request cannot
//! occupy the server.

use std::fmt;

use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use url::form_urlencoded;

/// Longest accepted `$filter` or `$orderby`, in bytes.
pub const MAX_LENGTH: usize = 8 * 1024;
/// Deepest accepted nesting of parentheses and `not`.
pub const MAX_DEPTH: usize = 16;
/// Largest accepted number of conditions in a filter.
pub const MAX_CONDITIONS: usize = 100;

/// What a field contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// A text.
    Text,
    /// A point in time.
    DateTime,
    /// A list of texts.
    TextList,
}

/// The fields of a resource that can be used in a query.
///
/// Implemented by [`TopicField`](crate::bcf::TopicField) and similar enums.
pub trait Field: Copy + Eq + fmt::Debug + 'static {
    /// All fields.
    const ALL: &'static [Self];

    /// The name in the query.
    fn name(self) -> &'static str;

    /// What the field contains, or `None` if it cannot be used in `$filter`.
    fn filter_kind(self) -> Option<FieldKind>;

    /// Whether the field can be used in `$orderby`.
    fn is_sortable(self) -> bool;
}

/// Defines an enum that implements [`Field`].
macro_rules! query_fields {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $text:literal, $kind:expr, $sortable:literal;)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$variant_meta])* $variant,)+
        }

        impl $crate::query::Field for $name {
            const ALL: &'static [Self] = &[$(Self::$variant),+];

            fn name(self) -> &'static str {
                match self { $(Self::$variant => $text,)+ }
            }

            fn filter_kind(self) -> Option<$crate::query::FieldKind> {
                match self { $(Self::$variant => $kind,)+ }
            }

            fn is_sortable(self) -> bool {
                match self { $(Self::$variant => $sortable,)+ }
            }
        }
    };
}
pub(crate) use query_fields;

/// A comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operator {
    /// `eq`
    Equal,
    /// `ne`
    NotEqual,
    /// `gt`
    Greater,
    /// `ge`
    GreaterOrEqual,
    /// `lt`
    Less,
    /// `le`
    LessOrEqual,
}

impl Operator {
    const ALL: [Self; 6] = [
        Self::Equal,
        Self::NotEqual,
        Self::Greater,
        Self::GreaterOrEqual,
        Self::Less,
        Self::LessOrEqual,
    ];

    /// The name in the query.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Equal => "eq",
            Self::NotEqual => "ne",
            Self::Greater => "gt",
            Self::GreaterOrEqual => "ge",
            Self::Less => "lt",
            Self::LessOrEqual => "le",
        }
    }
}

/// A value from the query. It is data: use it as a parameter of a database query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A text, without its quotes.
    Text(String),
    /// A point in time.
    DateTime(OffsetDateTime),
    /// No value.
    Null,
}

/// A condition on resources with the fields `F`.
///
/// The parser guarantees that a value fits its field: a text field has [`Value::Text`] or
/// [`Value::Null`] with `Equal` or `NotEqual`, and a time field has [`Value::DateTime`] with any
/// operator, or [`Value::Null`] with `Equal` or `NotEqual`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter<F> {
    /// All of at least two conditions.
    And(Vec<Self>),
    /// Any of at least two conditions.
    Or(Vec<Self>),
    /// The opposite.
    Not(Box<Self>),
    /// A comparison of a field with a value.
    Compare {
        /// The field.
        field: F,
        /// The comparison.
        operator: Operator,
        /// The value on the right.
        value: Value,
    },
    /// The list in the field contains this text.
    Contains {
        /// A field of the kind [`FieldKind::TextList`].
        field: F,
        /// The text to look for.
        value: String,
    },
}

impl<F: Field> fmt::Display for Filter<F> {
    /// Writes the filter as OData text. It still has to be encoded for a URL, which
    /// [`Query::to_query_string`] does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let join = |f: &mut fmt::Formatter<'_>, parts: &[Self], word| {
            for (index, part) in parts.iter().enumerate() {
                if index > 0 {
                    write!(f, " {word} ")?;
                }
                match part {
                    Self::And(_) | Self::Or(_) => write!(f, "({part})")?,
                    _ => write!(f, "{part}")?,
                }
            }
            Ok(())
        };
        match self {
            Self::And(parts) => join(f, parts, "and"),
            Self::Or(parts) => join(f, parts, "or"),
            Self::Not(part) => write!(f, "not ({part})"),
            Self::Compare {
                field,
                operator,
                value,
            } => {
                write!(f, "{} {} ", field.name(), operator.as_str())?;
                match value {
                    Value::Text(text) => write_text(f, text),
                    Value::DateTime(time) => {
                        f.write_str(&time.format(&Rfc3339).map_err(|_| fmt::Error)?)
                    }
                    Value::Null => f.write_str("null"),
                }
            }
            Self::Contains { field, value } => {
                write!(f, "{}/any(item: item eq ", field.name())?;
                write_text(f, value)?;
                f.write_str(")")
            }
        }
    }
}

fn write_text(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    write!(f, "'{}'", text.replace('\'', "''"))
}

/// One part of `$orderby`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderBy<F> {
    /// The field.
    pub field: F,
    /// Whether the largest value comes first.
    pub descending: bool,
}

/// The query options of a request for a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query<F> {
    /// `$filter`: which resources to return.
    pub filter: Option<Filter<F>>,
    /// `$orderby`: their order. If this is empty, use the default order in the specification.
    pub order_by: Vec<OrderBy<F>>,
    /// `$top`: the largest number of resources to return. A server should also have its own limit.
    pub top: Option<u32>,
    /// `$skip`: how many resources to leave out at the beginning.
    pub skip: Option<u32>,
}

impl<F> Default for Query<F> {
    fn default() -> Self {
        Self {
            filter: None,
            order_by: Vec::new(),
            top: None,
            skip: None,
        }
    }
}

impl<F: Field> Query<F> {
    /// Reads the part of a URL after `?`. Parameters whose name does not start with `$` are ignored.
    ///
    /// # Errors
    ///
    /// If an option is unknown, repeated or invalid.
    pub fn parse(query_string: &str) -> Result<Self, QueryError> {
        Self::from_pairs(form_urlencoded::parse(query_string.as_bytes()))
    }

    /// Like [`parse`](Self::parse), for names and values that are already decoded.
    ///
    /// # Errors
    ///
    /// If an option is unknown, repeated or invalid.
    pub fn from_pairs<N: AsRef<str>, V: AsRef<str>>(
        pairs: impl IntoIterator<Item = (N, V)>,
    ) -> Result<Self, QueryError> {
        let mut query = Self::default();
        let mut seen = Vec::new();
        for (name, value) in pairs {
            let option = match name.as_ref() {
                "$filter" => QueryOption::Filter,
                "$orderby" => QueryOption::OrderBy,
                "$top" => QueryOption::Top,
                "$skip" => QueryOption::Skip,
                name if name.starts_with('$') => {
                    return Err(QueryError::new(None, 0, Problem::UnsupportedOption));
                }
                _ => continue,
            };
            let fail = |position, problem| QueryError::new(Some(option), position, problem);
            if seen.contains(&option) {
                return Err(fail(0, Problem::RepeatedOption));
            }
            seen.push(option);
            let value = value.as_ref();
            if value.len() > MAX_LENGTH {
                return Err(fail(MAX_LENGTH, Problem::TooLong));
            }
            let number = || {
                let digits = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
                let number = value.parse().ok().filter(|_| digits);
                number.ok_or_else(|| fail(0, Problem::ExpectedNumber))
            };
            match option {
                QueryOption::Filter => {
                    let filter = Parser::new(value).filter();
                    query.filter = Some(filter.map_err(|(at, problem)| fail(at, problem))?);
                }
                QueryOption::OrderBy => {
                    let order = Parser::new(value).order_by();
                    query.order_by = order.map_err(|(at, problem)| fail(at, problem))?;
                }
                QueryOption::Top => query.top = Some(number()?),
                QueryOption::Skip => query.skip = Some(number()?),
            }
        }
        Ok(query)
    }

    /// Writes the options for a URL, without the leading `?`.
    #[must_use]
    pub fn to_query_string(&self) -> String {
        let mut output = form_urlencoded::Serializer::new(String::new());
        if let Some(filter) = &self.filter {
            output.append_pair("$filter", &filter.to_string());
        }
        if !self.order_by.is_empty() {
            let parts: Vec<_> = self
                .order_by
                .iter()
                .map(|OrderBy { field, descending }| {
                    let direction = if *descending { "desc" } else { "asc" };
                    format!("{} {direction}", field.name())
                })
                .collect();
            output.append_pair("$orderby", &parts.join(","));
        }
        if let Some(top) = self.top {
            output.append_pair("$top", &top.to_string());
        }
        if let Some(skip) = self.skip {
            output.append_pair("$skip", &skip.to_string());
        }
        output.finish()
    }
}

/// A query option that this module supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryOption {
    /// `$filter`
    Filter,
    /// `$orderby`
    OrderBy,
    /// `$top`
    Top,
    /// `$skip`
    Skip,
}

impl QueryOption {
    /// The name in the URL.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Filter => "$filter",
            Self::OrderBy => "$orderby",
            Self::Top => "$top",
            Self::Skip => "$skip",
        }
    }
}

/// Why a query was refused. The text never contains the query itself, so it can be sent to the
/// client and written to a log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryError {
    /// The option with the problem, if it is a supported one.
    pub option: Option<QueryOption>,
    /// Where the problem is: bytes from the start of the decoded value.
    pub position: usize,
    /// What the problem is.
    pub problem: Problem,
}

impl QueryError {
    fn new(option: Option<QueryOption>, position: usize, problem: Problem) -> Self {
        Self {
            option,
            position,
            problem,
        }
    }
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.option {
            Some(option) => write!(
                f,
                "{} at position {}: {}",
                option.as_str(),
                self.position,
                self.problem
            ),
            None => self.problem.fmt(f),
        }
    }
}

impl std::error::Error for QueryError {}

/// The kinds of problems in a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Problem {
    /// A name with `$` other than the four supported ones.
    UnsupportedOption,
    /// The same option twice.
    RepeatedOption,
    /// Longer than [`MAX_LENGTH`].
    TooLong,
    /// Nested deeper than [`MAX_DEPTH`].
    TooDeep,
    /// More than [`MAX_CONDITIONS`] conditions.
    TooManyConditions,
    /// The field does not exist or cannot be used here.
    UnknownField,
    /// The same field twice in `$orderby`.
    RepeatedField,
    /// Something else where a field name should be.
    ExpectedField,
    /// Something else where a comparison should be.
    ExpectedOperator,
    /// The comparison makes no sense for this field.
    OperatorNotAllowed,
    /// Something else where a text in single quotes should be.
    ExpectedText,
    /// A text without a closing quote.
    UnclosedText,
    /// Something else where a time with a time zone should be.
    ExpectedDateTime,
    /// Something else where `any(item: item eq '...')` should be.
    ExpectedAny,
    /// A missing `)`.
    ExpectedClosingParenthesis,
    /// Something after the end.
    UnexpectedInput,
    /// Something else where a whole number should be.
    ExpectedNumber,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnsupportedOption => "only $filter, $orderby, $top and $skip are supported",
            Self::RepeatedOption => "the option may appear only once",
            Self::TooLong => "the value is too long",
            Self::TooDeep => "too many nested parentheses",
            Self::TooManyConditions => "too many conditions",
            Self::UnknownField => "this field cannot be used here",
            Self::RepeatedField => "the field may appear only once",
            Self::ExpectedField => "expected the name of a field",
            Self::ExpectedOperator => "expected eq, ne, gt, ge, lt or le",
            Self::OperatorNotAllowed => "this comparison cannot be used with the field or value",
            Self::ExpectedText => "expected a text in single quotes",
            Self::UnclosedText => "the text has no closing quote",
            Self::ExpectedDateTime => "expected a time such as 2024-05-31T12:00:00Z",
            Self::ExpectedAny => "expected any(item: item eq 'text')",
            Self::ExpectedClosingParenthesis => "expected a closing parenthesis",
            Self::UnexpectedInput => "unexpected text after the end",
            Self::ExpectedNumber => "expected a whole number that is not too large",
        })
    }
}

type Parsed<T> = Result<T, (usize, Problem)>;

/// A recursive descent parser. `depth` limits the recursion.
struct Parser<'a, F> {
    input: &'a str,
    position: usize,
    depth: usize,
    conditions: usize,
    fields: std::marker::PhantomData<F>,
}

impl<'a, F: Field> Parser<'a, F> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            position: 0,
            depth: 0,
            conditions: 0,
            fields: std::marker::PhantomData,
        }
    }

    fn filter(mut self) -> Parsed<Filter<F>> {
        let filter = self.any_of()?;
        self.end()?;
        Ok(filter)
    }

    fn order_by(mut self) -> Parsed<Vec<OrderBy<F>>> {
        let mut parts: Vec<OrderBy<F>> = Vec::new();
        loop {
            let (start, field) = self.field()?;
            if !field.is_sortable() {
                return Err((start, Problem::UnknownField));
            }
            if parts.iter().any(|part| part.field == field) {
                return Err((start, Problem::RepeatedField));
            }
            let descending = self.keyword("desc");
            if !descending {
                self.keyword("asc");
            }
            parts.push(OrderBy { field, descending });
            if !self.symbol(b',') {
                break;
            }
        }
        self.end()?;
        Ok(parts)
    }

    /// `or` binds weaker than `and`.
    fn any_of(&mut self) -> Parsed<Filter<F>> {
        let first = self.all_of()?;
        let mut parts = vec![first];
        while self.keyword("or") {
            parts.push(self.all_of()?);
        }
        Ok(single_or(parts, Filter::Or))
    }

    fn all_of(&mut self) -> Parsed<Filter<F>> {
        let first = self.condition()?;
        let mut parts = vec![first];
        while self.keyword("and") {
            parts.push(self.condition()?);
        }
        Ok(single_or(parts, Filter::And))
    }

    fn condition(&mut self) -> Parsed<Filter<F>> {
        if self.keyword("not") {
            return self.nested(|parser| Ok(Filter::Not(Box::new(parser.condition()?))));
        }
        if self.symbol(b'(') {
            return self.nested(|parser| {
                let filter = parser.any_of()?;
                parser.close()?;
                Ok(filter)
            });
        }
        let (start, field) = self.field()?;
        self.conditions += 1;
        if self.conditions > MAX_CONDITIONS {
            return Err((start, Problem::TooManyConditions));
        }
        match field.filter_kind() {
            None => Err((start, Problem::UnknownField)),
            Some(FieldKind::TextList) => self.contains(field),
            Some(FieldKind::Text) => self.compare(field, false),
            Some(FieldKind::DateTime) => self.compare(field, true),
        }
    }

    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err((self.position, Problem::TooDeep));
        }
        let result = parse(self);
        self.depth -= 1;
        result
    }

    fn compare(&mut self, field: F, is_time: bool) -> Parsed<Filter<F>> {
        self.skip_spaces();
        let start = self.position;
        let word = self.word();
        let operator = Operator::ALL
            .into_iter()
            .find(|operator| operator.as_str() == word)
            .ok_or((start, Problem::ExpectedOperator))?;
        let is_equality = matches!(operator, Operator::Equal | Operator::NotEqual);
        let value = if self.keyword("null") {
            Value::Null
        } else if is_time {
            Value::DateTime(self.date_time()?)
        } else {
            Value::Text(self.text()?)
        };
        // Order exists only between two times.
        if !is_equality && !matches!(value, Value::DateTime(_)) {
            return Err((start, Problem::OperatorNotAllowed));
        }
        Ok(Filter::Compare {
            field,
            operator,
            value,
        })
    }

    /// `/any(name: name eq 'text')`, after the field.
    fn contains(&mut self, field: F) -> Parsed<Filter<F>> {
        self.skip_spaces();
        let start = self.position;
        let found = self.symbol(b'/') && self.keyword("any") && self.symbol(b'(');
        self.skip_spaces();
        let name = self.word();
        let found = found && !name.is_empty() && self.symbol(b':') && self.keyword(name);
        if !(found && self.keyword("eq")) {
            return Err((start, Problem::ExpectedAny));
        }
        let value = self.text()?;
        self.close()?;
        Ok(Filter::Contains { field, value })
    }

    fn field(&mut self) -> Parsed<(usize, F)> {
        self.skip_spaces();
        let start = self.position;
        let word = self.word();
        if word.is_empty() {
            return Err((start, Problem::ExpectedField));
        }
        F::ALL
            .iter()
            .find(|field| field.name() == word)
            .map(|field| (start, *field))
            .ok_or((start, Problem::UnknownField))
    }

    /// A text in single quotes. A quote inside is written twice.
    fn text(&mut self) -> Parsed<String> {
        self.skip_spaces();
        let start = self.position;
        if !self.symbol(b'\'') {
            return Err((start, Problem::ExpectedText));
        }
        let mut text = String::new();
        loop {
            let rest = &self.input[self.position..];
            let length = rest.find('\'').ok_or((start, Problem::UnclosedText))?;
            text.push_str(&rest[..length]);
            self.position += length + 1;
            if self.rest().first() != Some(&b'\'') {
                return Ok(text);
            }
            text.push('\'');
            self.position += 1;
        }
    }

    fn date_time(&mut self) -> Parsed<OffsetDateTime> {
        self.skip_spaces();
        let start = self.position;
        let length = self
            .rest()
            .iter()
            .take_while(|byte| byte.is_ascii_alphanumeric() || b"-+:.".contains(byte))
            .count();
        let text = &self.input[start..start + length];
        self.position += length;
        if let Ok(time) = OffsetDateTime::parse(text, &Rfc3339) {
            return Ok(time);
        }
        // Examples in the specification contain `+01:00` without encoding, and `+` means a space in
        // a query string. So `2015-12-05T00:00:00 01:00` is what such a client really sends.
        if let [b' ', offset @ ..] = self.rest()
            && let [b'0'..=b'9', b'0'..=b'9', b':', b'0'..=b'9', b'0'..=b'9', ..] = offset
        {
            let offset = &self.input[self.position + 1..self.position + 6];
            if let Ok(time) = OffsetDateTime::parse(&format!("{text}+{offset}"), &Rfc3339) {
                self.position += 6;
                return Ok(time);
            }
        }
        Err((start, Problem::ExpectedDateTime))
    }

    fn close(&mut self) -> Parsed<()> {
        self.skip_spaces();
        let start = self.position;
        if self.symbol(b')') {
            Ok(())
        } else {
            Err((start, Problem::ExpectedClosingParenthesis))
        }
    }

    fn end(&mut self) -> Parsed<()> {
        self.skip_spaces();
        if self.rest().is_empty() {
            Ok(())
        } else {
            Err((self.position, Problem::UnexpectedInput))
        }
    }

    fn rest(&self) -> &'a [u8] {
        &self.input.as_bytes()[self.position..]
    }

    fn skip_spaces(&mut self) {
        let is_space = |byte: &&u8| matches!(byte, b' ' | b'\t');
        self.position += self.rest().iter().take_while(is_space).count();
    }

    fn symbol(&mut self, symbol: u8) -> bool {
        self.skip_spaces();
        let found = self.rest().first() == Some(&symbol);
        self.position += usize::from(found);
        found
    }

    /// Reads ASCII letters, digits and `_`. May be empty.
    fn word(&mut self) -> &'a str {
        let is_word = |byte: &&u8| byte.is_ascii_alphanumeric() || **byte == b'_';
        let length = self.rest().iter().take_while(is_word).count();
        let word = &self.input[self.position..self.position + length];
        self.position += length;
        word
    }

    /// Reads the word if it is this one, and nothing otherwise.
    fn keyword(&mut self, keyword: &str) -> bool {
        self.skip_spaces();
        let start = self.position;
        let found = self.word() == keyword;
        if !found {
            self.position = start;
        }
        found
    }
}

fn single_or<F>(mut parts: Vec<Filter<F>>, join: fn(Vec<Filter<F>>) -> Filter<F>) -> Filter<F> {
    match parts.pop() {
        Some(only) if parts.is_empty() => only,
        Some(last) => {
            parts.push(last);
            join(parts)
        }
        None => join(parts),
    }
}
