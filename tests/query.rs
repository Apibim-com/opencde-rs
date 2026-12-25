//! Tests of `$filter`, `$orderby`, `$top` and `$skip`.

use opencde::{
    bcf::{CommentField, TopicEventField, TopicField},
    query::{
        Field, FieldKind, Filter, MAX_CONDITIONS, MAX_DEPTH, MAX_LENGTH, Operator, OrderBy,
        Problem, Query, QueryOption, Value,
    },
};
use proptest::prelude::*;
use time::{Duration, OffsetDateTime, UtcOffset, macros::datetime};

fn filter(text: &str) -> Result<Filter<TopicField>, (usize, Problem)> {
    match Query::from_pairs([("$filter", text)]) {
        Ok(query) => Ok(query.filter.unwrap()),
        Err(error) => {
            assert_eq!(error.option, Some(QueryOption::Filter));
            Err((error.position, error.problem))
        }
    }
}

fn is(field: TopicField, text: &str) -> Filter<TopicField> {
    Filter::Compare {
        field,
        operator: Operator::Equal,
        value: Value::Text(text.to_owned()),
    }
}

#[test]
fn reads_a_combination_of_conditions_and_order() {
    // The same shape as an example in section 3.2.1 of BCF API, with `+` as a real client sends it.
    let query = Query::<TopicField>::parse(
        "$filter=assigned_to eq 'a@example.com' and topic_status eq 'Open' \
         and creation_date gt 2015-12-05T00:00:00+01:00&$orderby=modified_date desc",
    )
    .unwrap();
    assert_eq!(
        query.filter,
        Some(Filter::And(vec![
            is(TopicField::AssignedTo, "a@example.com"),
            is(TopicField::TopicStatus, "Open"),
            Filter::Compare {
                field: TopicField::CreationDate,
                operator: Operator::Greater,
                value: Value::DateTime(datetime!(2015-12-05 00:00 +1)),
            },
        ]))
    );
    assert_eq!(
        query.order_by,
        [OrderBy {
            field: TopicField::ModifiedDate,
            descending: true
        }]
    );
}

#[test]
fn reads_labels() {
    let expected = Filter::Or(vec![
        Filter::Contains {
            field: TopicField::Labels,
            value: "Architecture".into(),
        },
        Filter::Contains {
            field: TopicField::Labels,
            value: "Heating".into(),
        },
    ]);
    for text in [
        "labels/any(label: label eq 'Architecture') or labels/any(label: label eq 'Heating')",
        "labels/any(x:x eq 'Architecture') or labels/any( y : y eq 'Heating' )",
    ] {
        assert_eq!(filter(text), Ok(expected.clone()), "{text}");
    }
}

#[test]
fn reads_events_and_pages() {
    let query =
        Query::<TopicEventField>::parse("$filter=topic_guid eq 'A2'&$top=5&$skip=10&other=1")
            .unwrap();
    assert_eq!((query.top, query.skip), (Some(5), Some(10)));

    let query = Query::<CommentField>::parse("$orderby=date").unwrap();
    assert!(!query.order_by[0].descending);
    assert_eq!(Query::<CommentField>::parse("").unwrap(), Query::default());
}

#[test]
fn and_binds_stronger_than_or() {
    let [a, b, c] = ["a", "b", "c"].map(|text| is(TopicField::Stage, text));
    let all = |parts: &[&Filter<_>]| Filter::And(parts.iter().map(|&part| part.clone()).collect());
    let any = |parts: &[&Filter<_>]| Filter::Or(parts.iter().map(|&part| part.clone()).collect());
    assert_eq!(
        filter("stage eq 'a' or stage eq 'b' and stage eq 'c'"),
        Ok(any(&[&a, &all(&[&b, &c])]))
    );
    assert_eq!(
        filter("(stage eq 'a' or stage eq 'b') and stage eq 'c'"),
        Ok(all(&[&any(&[&a, &b]), &c]))
    );
    assert_eq!(
        filter("not stage eq 'a' and stage eq 'b'"),
        Ok(all(&[&Filter::Not(Box::new(a.clone())), &b]))
    );
}

#[test]
fn quotes_in_a_text_are_written_twice() {
    for (text, expected) in [
        ("''", ""),
        ("'it''s'", "it's"),
        ("''''", "'"),
        ("' OR 1=1 --'", " OR 1=1 --"),
        ("'a'' or stage eq ''b'", "a' or stage eq 'b"),
        ("'Балка №1 ✓'", "Балка №1 ✓"),
        (r"'\'", r"\"),
    ] {
        let text = format!("stage eq {text}");
        assert_eq!(filter(&text), Ok(is(TopicField::Stage, expected)), "{text}");
    }
}

#[test]
fn a_plus_that_became_a_space_is_understood() {
    let with_offset = datetime!(2015-12-05 00:00 +1);
    let in_utc = datetime!(2015-12-05 00:00 UTC);
    for (text, expected) in [
        ("2015-12-05T00:00:00+01:00", with_offset),
        ("2015-12-05T00:00:00 01:00", with_offset),
        ("2015-12-05T00:00:00.000 01:00 ", with_offset),
        ("2015-12-05T00:00:00Z", in_utc),
        ("2015-12-05T00:00:00-00:00", in_utc),
    ] {
        let text = format!("creation_date ge {text}");
        let Ok(Filter::Compare { value, .. }) = filter(&text) else {
            panic!("{text}");
        };
        assert_eq!(value, Value::DateTime(expected), "{text}");
    }
}

#[test]
fn refuses_everything_else() {
    use Problem::*;
    for (text, position, problem) in [
        ("", 0, ExpectedField),
        ("'a' eq stage", 0, ExpectedField),
        ("password eq 'x'", 0, UnknownField),
        ("Stage eq 'x'", 0, UnknownField),
        // Only for sorting.
        ("server_assigned_id eq 'x'", 0, UnknownField),
        ("stage", 5, ExpectedOperator),
        ("stage = 'x'", 6, ExpectedOperator),
        ("stage EQ 'x'", 6, ExpectedOperator),
        ("stage like 'x'", 6, ExpectedOperator),
        ("stage gt 'x'", 6, OperatorNotAllowed),
        ("creation_date gt null", 14, OperatorNotAllowed),
        ("stage eq x", 9, ExpectedText),
        ("stage eq \"x\"", 9, ExpectedText),
        ("stage eq 1", 9, ExpectedText),
        ("stage eq 'x", 9, UnclosedText),
        ("stage eq 'x''", 9, UnclosedText),
        (
            "creation_date eq '2015-12-05T00:00:00Z'",
            17,
            ExpectedDateTime,
        ),
        ("creation_date eq 2015-12-05", 17, ExpectedDateTime),
        ("creation_date eq 2015-12-05T00:00:00", 17, ExpectedDateTime),
        (
            "creation_date eq 2015-13-05T00:00:00Z",
            17,
            ExpectedDateTime,
        ),
        (
            "creation_date eq 2015-12-05T00:00:00 99:00",
            17,
            ExpectedDateTime,
        ),
        (
            "creation_date eq 2015-12-05T00:00:00 ямала",
            17,
            ExpectedDateTime,
        ),
        ("labels eq 'x'", 7, ExpectedAny),
        ("labels/all(l: l eq 'x')", 6, ExpectedAny),
        ("labels/any(l: m eq 'x')", 6, ExpectedAny),
        ("labels/any(l: l ne 'x')", 6, ExpectedAny),
        ("labels/any(l: l eq 'x'", 22, ExpectedClosingParenthesis),
        ("(stage eq 'x'", 13, ExpectedClosingParenthesis),
        ("stage eq 'x')", 12, UnexpectedInput),
        ("stage eq 'x'; DROP TABLE topics", 12, UnexpectedInput),
        ("stage eq 'x' stage eq 'y'", 13, UnexpectedInput),
        ("stage eq 'x' and", 16, ExpectedField),
        ("contains(stage, 'x')", 0, UnknownField),
        ("1 eq 1", 0, UnknownField),
    ] {
        assert_eq!(filter(text), Err((position, problem)), "{text}");
    }
}

#[test]
fn refuses_wrong_options() {
    use Problem::*;
    for (query, problem) in [
        ("$select=title", UnsupportedOption),
        ("$Filter=stage eq 'x'", UnsupportedOption),
        ("$top=1&$top=2", RepeatedOption),
        ("$top=", ExpectedNumber),
        ("$top=-1", ExpectedNumber),
        ("$top=%2B1", ExpectedNumber),
        ("$top=1;", ExpectedNumber),
        ("$top=4294967296", ExpectedNumber),
        ("$skip=1.5", ExpectedNumber),
        ("$orderby=", ExpectedField),
        ("$orderby=title", UnknownField),
        ("$orderby=stage", UnknownField),
        ("$orderby=index,index desc", RepeatedField),
        ("$orderby=index down", UnexpectedInput),
        ("$orderby=index,", ExpectedField),
    ] {
        let error = Query::<TopicField>::parse(query).unwrap_err();
        assert_eq!(error.problem, problem, "{query}");
    }
}

#[test]
fn an_error_does_not_repeat_the_input() {
    let query = "$filter=stage eq 'x' <script>secret</script>";
    let error = Query::<TopicField>::parse(query).unwrap_err().to_string();
    assert_eq!(
        error,
        "$filter at position 13: unexpected text after the end"
    );
}

#[test]
fn size_is_limited() {
    let nested = |depth| format!("{}stage eq 'x'{}", "(".repeat(depth), ")".repeat(depth));
    assert!(filter(&nested(MAX_DEPTH)).is_ok());
    assert_eq!(
        filter(&nested(MAX_DEPTH + 1)).unwrap_err().1,
        Problem::TooDeep
    );
    let negated = |depth| format!("{}stage eq 'x'", "not ".repeat(depth));
    assert!(filter(&negated(MAX_DEPTH)).is_ok());
    assert_eq!(
        filter(&negated(MAX_DEPTH + 1)).unwrap_err().1,
        Problem::TooDeep
    );
    // Groups next to each other are not nested.
    assert!(filter(&vec!["(stage eq 'x')"; MAX_DEPTH + 1].join(" and ")).is_ok());

    let many = |count| vec!["stage eq 'x'"; count].join(" or ");
    assert!(filter(&many(MAX_CONDITIONS)).is_ok());
    assert_eq!(
        filter(&many(MAX_CONDITIONS + 1)).unwrap_err().1,
        Problem::TooManyConditions
    );

    let long = |length: usize| format!("stage eq '{}'", "x".repeat(length - 11));
    assert!(filter(&long(MAX_LENGTH)).is_ok());
    assert_eq!(
        filter(&long(MAX_LENGTH + 1)).unwrap_err().1,
        Problem::TooLong
    );
}

/// Any filter that the parser can produce.
fn any_filter() -> impl Strategy<Value = Filter<TopicField>> {
    let fields: Vec<_> = TopicField::ALL
        .iter()
        .copied()
        .filter(|field| field.filter_kind().is_some())
        .collect();
    let offsets = (-23i8..=23, 0i8..=59);
    let times = (0i64..4_000_000_000, 0i64..1_000_000_000, offsets).prop_map(
        |(seconds, nanoseconds, (hours, minutes))| {
            let offset = UtcOffset::from_hms(hours, minutes * hours.signum(), 0).unwrap();
            let time = OffsetDateTime::from_unix_timestamp(seconds).unwrap();
            (time + Duration::nanoseconds(nanoseconds)).to_offset(offset)
        },
    );
    // Characters with a meaning somewhere, and any others.
    let texts = prop_oneof!["[ '\"\\\\%_;&+=#()-]{0,12}", "\\PC{0,12}", any::<String>()];
    let operators = prop::sample::select(vec![
        Operator::Equal,
        Operator::NotEqual,
        Operator::Greater,
        Operator::GreaterOrEqual,
        Operator::Less,
        Operator::LessOrEqual,
    ]);
    let condition = (
        prop::sample::select(fields),
        operators,
        texts,
        times,
        any::<bool>(),
    );
    let condition = condition.prop_map(|(field, operator, text, time, null)| {
        let is_equality = matches!(operator, Operator::Equal | Operator::NotEqual);
        let equality = if is_equality {
            operator
        } else {
            Operator::Equal
        };
        match field.filter_kind().unwrap() {
            FieldKind::TextList => Filter::Contains { field, value: text },
            _ if null => Filter::Compare {
                field,
                operator: equality,
                value: Value::Null,
            },
            FieldKind::Text => Filter::Compare {
                field,
                operator: equality,
                value: Value::Text(text),
            },
            FieldKind::DateTime => Filter::Compare {
                field,
                operator,
                value: Value::DateTime(time),
            },
        }
    });
    condition.prop_recursive(4, 24, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 2..4).prop_map(Filter::And),
            prop::collection::vec(inner.clone(), 2..4).prop_map(Filter::Or),
            inner.prop_map(|part| Filter::Not(Box::new(part))),
        ]
    })
}

proptest! {
    /// Whatever a value contains, it comes back as the same value and changes nothing around it.
    #[test]
    fn a_written_query_is_read_back(filter in any_filter(), top in any::<Option<u32>>()) {
        let order_by = vec![OrderBy { field: TopicField::Index, descending: true }];
        let query = Query { filter: Some(filter), order_by, top, skip: None };
        prop_assert_eq!(Query::parse(&query.to_query_string()), Ok(query));
    }

    #[test]
    fn no_input_causes_a_panic(text in any::<String>()) {
        let _ = Query::<TopicField>::parse(&text);
        let _ = filter(&text);
    }

    /// Input made of valid words gets further into the parser.
    #[test]
    fn no_order_of_words_causes_a_panic(words in prop::collection::vec(
        prop::sample::select(vec![
            "stage", "creation_date", "labels", "/any(", "x", ":", "eq", "gt", "null", "and", "or",
            "not", "(", ")", "'", "''", "'a'", "2015-12-05T00:00:00", "Z", "+01:00", "01:00", "é",
        ]),
        0..20,
    ), separator in prop::sample::select(vec!["", " "])) {
        let _ = filter(&words.join(separator));
    }
}
