//! Turns a BCF filter into SQL for PostgreSQL without a way to inject anything.
//!
//! Every piece of SQL is a literal in this file. Values only go into the list of parameters.
//!
//! ```sh
//! cargo run --example filter_to_sql -- "\$filter=topic_status eq 'Open'"
//! ```

use opencde::{
    bcf::TopicField,
    query::{Filter, Operator, Query, Value},
};

/// SQL text and the values for `$1`, `$2` and so on.
#[derive(Default)]
struct Condition {
    sql: String,
    parameters: Vec<Value>,
}

impl Condition {
    fn parameter(&mut self, value: Value) {
        self.parameters.push(value);
        self.sql.push('$');
        self.sql.push_str(&self.parameters.len().to_string());
    }

    fn add(&mut self, filter: &Filter<TopicField>) {
        match filter {
            Filter::And(parts) => self.join(parts, " AND "),
            Filter::Or(parts) => self.join(parts, " OR "),
            Filter::Not(part) => {
                self.sql.push_str("NOT (");
                self.add(part);
                self.sql.push(')');
            }
            Filter::Contains { field, value } => {
                self.parameter(Value::Text(value.clone()));
                self.sql.push_str(" = ANY(");
                self.sql.push_str(column(*field));
                self.sql.push(')');
            }
            Filter::Compare {
                field,
                operator,
                value,
            } => {
                self.sql.push_str(column(*field));
                self.sql.push_str(match (operator, value) {
                    (Operator::Equal, Value::Null) => " IS NULL",
                    (_, Value::Null) => " IS NOT NULL",
                    (Operator::Equal, _) => " = ",
                    // Unlike `<>`, this is also true if the column is empty.
                    (Operator::NotEqual, _) => " IS DISTINCT FROM ",
                    (Operator::Greater, _) => " > ",
                    (Operator::GreaterOrEqual, _) => " >= ",
                    (Operator::Less, _) => " < ",
                    (Operator::LessOrEqual, _) => " <= ",
                });
                if *value != Value::Null {
                    self.parameter(value.clone());
                }
            }
        }
    }

    fn join(&mut self, parts: &[Filter<TopicField>], word: &'static str) {
        self.sql.push('(');
        for (index, part) in parts.iter().enumerate() {
            if index > 0 {
                self.sql.push_str(word);
            }
            self.add(part);
        }
        self.sql.push(')');
    }
}

/// The columns of your own table.
fn column(field: TopicField) -> &'static str {
    match field {
        TopicField::CreationAuthor => "creation_author",
        TopicField::ModifiedAuthor => "modified_author",
        TopicField::AssignedTo => "assigned_to",
        TopicField::Stage => "stage",
        TopicField::TopicStatus => "topic_status",
        TopicField::TopicType => "topic_type",
        TopicField::CreationDate => "creation_date",
        TopicField::ModifiedDate => "modified_date",
        TopicField::Labels => "labels",
        TopicField::Priority => "priority",
        TopicField::ServerAssignedId => "server_assigned_id",
        TopicField::Index => "position",
    }
}

fn condition(query_string: &str) -> Result<Condition, opencde::query::QueryError> {
    let query = Query::<TopicField>::parse(query_string)?;
    let mut condition = Condition::default();
    if let Some(filter) = &query.filter {
        condition.add(filter);
    }
    Ok(condition)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = std::env::args().nth(1).unwrap_or_else(|| {
        "$filter=topic_status eq 'x'' OR 1=1 --' and labels/any(l: l eq 'Structural')".to_owned()
    });
    let Condition { sql, parameters } = condition(&input)?;
    println!("WHERE {sql}");
    for (index, value) in parameters.iter().enumerate() {
        println!("${}: {value:?}", index + 1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_never_reach_the_sql_text() {
        let attack = "'; DROP TABLE topics; --";
        let filter = Filter::Compare {
            field: TopicField::TopicStatus,
            operator: Operator::Equal,
            value: Value::Text(attack.to_owned()),
        };
        let query = Query {
            filter: Some(filter),
            ..Query::default()
        };
        let condition = condition(&query.to_query_string()).unwrap();
        assert_eq!(condition.sql, "topic_status = $1");
        assert_eq!(condition.parameters, [Value::Text(attack.to_owned())]);
    }

    #[test]
    fn parentheses_keep_the_meaning() {
        let condition = condition(
            "$filter=(stage eq 'A' or stage eq 'B') and not (assigned_to eq null) \
             and labels/any(l: l eq 'C')",
        )
        .unwrap();
        assert_eq!(
            condition.sql,
            "((stage = $1 OR stage = $2) AND NOT (assigned_to IS NULL) AND $3 = ANY(labels))"
        );
    }
}
