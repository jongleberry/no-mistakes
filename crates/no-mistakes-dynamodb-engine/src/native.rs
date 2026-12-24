mod syntax;
use crate::facts::{
    DynamoFileFacts, DynamoLanguage as Lang, DynamoOpKind as Kind, DynamoOperationFact as Op,
    DynamoPaginationState as State, StaticValue,
};
use crate::go::syntax::{children, text};
use std::path::Path;
use syntax::{args, nodes, pages, request};
use tree_sitter::{Node, Parser};

pub fn language(path: &Path) -> Option<Lang> {
    match path.extension()?.to_str()? {
        "cs" => Some(Lang::CSharp),
        "swift" => Some(Lang::Swift),
        _ => None,
    }
}

pub fn extract(language: Lang, file: &str, source: &str) -> DynamoFileFacts {
    let mut facts = DynamoFileFacts {
        file: file.into(),
        language,
        operations: vec![],
        unresolved_send_lines: vec![],
        parse_error: None,
    };
    let cs = language == Lang::CSharp;
    let conditional = no_mistakes_csharp::analyze(source);
    let tree = if cs {
        no_mistakes_csharp::parse_conditional(&conditional)
    } else {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_swift::LANGUAGE.into())
            .ok()
            .and_then(|()| parser.parse(source, None))
    };
    let Some(root) = tree
        .as_ref()
        .map(|t| t.root_node())
        .filter(|n| !n.has_error())
    else {
        facts.parse_error = Some(format!("Could not parse {language:?} source"));
        return facts;
    };
    let imported = |name: &str| {
        if cs {
            syntax::nodes(root).any(|n| {
                n.kind() == "using_directive"
                    && conditional.guards_at(n.start_byte()).is_empty()
                    && n.parent().is_some_and(|parent| {
                        parent.kind() == "compilation_unit"
                            || (parent.kind() == "file_scoped_namespace_declaration"
                                && parent
                                    .parent()
                                    .is_some_and(|root| root.kind() == "compilation_unit"))
                    })
                    && children(n).count() == 1
                    && children(n).any(|v| text(v, source) == name)
            })
        } else {
            children(root).any(|n| {
                n.kind() == "import_declaration"
                    && children(n).count() == 1
                    && children(n).any(|v| text(v, source) == name)
            })
        }
    };
    if !imported(if cs {
        "Amazon.DynamoDBv2"
    } else {
        "AWSDynamoDB"
    }) {
        return facts;
    }
    let model = !cs || imported("Amazon.DynamoDBv2.Model");
    let client = if cs {
        "AmazonDynamoDBClient"
    } else {
        "DynamoDBClient"
    };
    let shadowed = syntax::declared_names(root, source);
    for call in
        nodes(root).filter(|n| matches!(n.kind(), "invocation_expression" | "call_expression"))
    {
        let Some(target) = call.named_child(0) else {
            continue;
        };
        let Some((recv, method)) = text(target, source).rsplit_once('.') else {
            continue;
        };
        let Some((name, kind)) = operation(cs, recv, method) else {
            continue;
        };
        let line = call.start_position().row + 1;
        let receiver = if cs && matches!(kind, Kind::PaginateQuery | Kind::PaginateScan) {
            recv.strip_suffix(".Paginators").unwrap_or(recv)
        } else {
            recv
        };
        let input = format!("{name}{}", if cs { "Request" } else { "Input" });
        let Some(req) = request(call, source, cs, receiver, client, &input)
            .filter(|_| model && !shadowed.contains(client) && !shadowed.contains(input.as_str()))
        else {
            facts.unresolved_send_lines.push(line);
            continue;
        };
        let mut op = Op::new(language, file.into(), line, kind);
        op.pagination = match kind {
            Kind::PaginateQuery | Kind::PaginateScan => pages(call, source, cs),
            Kind::GetItem => State::NotApplicable,
            _ => State::Unknown,
        };
        op.in_loop = std::iter::successors(call.parent(), |n| n.parent()).any(|n| {
            matches!(
                n.kind(),
                "for_statement"
                    | "foreach_statement"
                    | "while_statement"
                    | "do_statement"
                    | "repeat_while_statement"
            )
        });
        let fields = if cs {
            req.child_by_field_name("initializer")
        } else {
            args(req, false)
        };
        for field in fields.into_iter().flat_map(children) {
            if let (Some(k), Some(v)) = (field.named_child(0), field.named_child(1)) {
                apply(&mut op, text(k, source), v, source);
            }
        }
        facts.operations.push(op);
    }
    facts
}

fn apply(op: &mut Op, key: &str, value: Node<'_>, source: &str) {
    let raw = text(value, source);
    let string = || {
        matches!(value.kind(), "line_string_literal" | "string_literal")
            .then(|| raw.strip_prefix('"')?.strip_suffix('"'))
            .flatten()
            .filter(|s| !s.contains('\\'))
            .map(|s| StaticValue::Known(s.into()))
            .unwrap_or_default()
    };
    match key {
        "TableName" | "tableName" => op.table = string(),
        "IndexName" | "indexName" => {
            op.index_name_specified = true;
            op.index_name = string();
            op.index_name_uncertain = op.index_name.known().is_none();
        }
        "Limit" | "limit" => op.limit = raw.parse().map(StaticValue::Known).unwrap_or_default(),
        "KeyConditionExpression" | "keyConditionExpression" => {
            op.key_condition_expression = string();
        }
        "FilterExpression" | "filterExpression" => op.filter_expression = string(),
        "ConsistentRead" | "consistentRead" => {
            op.consistent_read = raw.parse().map(StaticValue::Known).unwrap_or_default();
            op.consistent_read_uncertain = op.consistent_read.known().is_none();
        }
        "ExpressionAttributeNames" | "expressionAttributeNames" => {
            op.expression_attribute_names_uncertain = true;
        }
        _ => {}
    }
}

fn operation(cs: bool, recv: &str, method: &str) -> Option<(&'static str, Kind)> {
    Some(match (cs, method) {
        (true, "QueryAsync") | (false, "query") => ("Query", Kind::Query),
        (true, "ScanAsync") | (false, "scan") => ("Scan", Kind::Scan),
        (true, "GetItemAsync") | (false, "getItem") => ("GetItem", Kind::GetItem),
        (true, "Query") if recv.ends_with(".Paginators") => ("Query", Kind::PaginateQuery),
        (true, "Scan") if recv.ends_with(".Paginators") => ("Scan", Kind::PaginateScan),
        (false, "queryPaginated") => ("Query", Kind::PaginateQuery),
        (false, "scanPaginated") => ("Scan", Kind::PaginateScan),
        _ => return None,
    })
}
