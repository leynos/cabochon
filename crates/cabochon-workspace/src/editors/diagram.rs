//! A deliberately small Mermaid flowchart grammar with source-located errors.
use chumsky::prelude::*;
use logos::Logos;
use serde_json::{Value, json};

use super::{Error, Projection, Provider, Result, decode};

inventory::submit! {Provider{name:"cabochon.diagram",project}}

/// Each line describes one labelled or unlabelled directed edge.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Logos)]
#[logos(skip r"[ \t]+")]
enum Token<'a> {
    /// Stable address within the graph.
    #[regex(r"[A-Za-z][A-Za-z0-9_]*")]
    Name(&'a str),
    /// Bounded integer attribute on a node.
    #[regex(r"\[-?[0-9]+\]", |lex|lex.slice().trim_matches(['[',']']).parse::<i64>().ok())]
    Number(i64),
    /// Directed connector.
    #[token("-->")]
    Arrow,
}

/// Optional numeric label and stable name.
type Vertex<'a> = (&'a str, Option<i64>);

/// Locate the first unexpected byte and convert it to a character column.
fn column(line: &str, offset: usize) -> usize {
    line.get(..offset).unwrap_or(line).chars().count() + 1
}

/// Preserve the lexer position even when the parser reaches the end.
fn edge(line: &str) -> std::result::Result<(Vertex<'_>, Vertex<'_>), usize> {
    let (tokens, positions): (Vec<_>, Vec<_>) = Token::lexer(line)
        .spanned()
        .map(|(item, span)| {
            item.map(|t| (t, span.start))
                .map_err(|()| column(line, span.start))
        })
        .collect::<std::result::Result<_, _>>()?;
    let name = select! {Token::Name(name)=>name};
    let amount = select! {Token::Number(n)=>n};
    let vertex = name.then(amount.or_not());
    let grammar = vertex
        .then_ignore(just::<_, _, extra::Err<Simple<'_, Token<'_>>>>(
            Token::Arrow,
        ))
        .then(vertex);
    let result: std::result::Result<_, Vec<Simple<'_, Token<'_>>>> =
        grammar.parse(tokens.as_slice()).into_result();
    result.map_err(|errors| {
        let pos = errors
            .first()
            .and_then(|e| positions.get(e.span().start))
            .copied()
            .unwrap_or(line.len());
        column(line, pos)
    })
}

/// Diagnostics remain part of the presentation, never the editable body.
fn diagram(source: &str) -> Value {
    let mut lines = source.lines();
    let heading = lines.next().unwrap_or_default().trim();
    if !matches!(heading, "flowchart LR" | "flowchart TD") {
        return json!({"line":1,"column":1,"error":"expected flowchart LR or flowchart TD"});
    }
    let mut edges = vec![];
    for (offset, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match edge(line) {
            Ok(pair) => edges.push(pair),
            Err(at) => return json!({"line":offset+2,"column":at,"error":"expected A[1] --> B[2]"}),
        }
    }
    if edges.is_empty() {
        return json!({"line":2,"column":1,"error":"add a directed edge"});
    }
    json!({"heading":heading,"edges":edges})
}

/// The same text survives invalid drafts and recovery on a different host.
fn project(source: Value, change: Option<Value>) -> Result<Projection> {
    let text: String = decode(change.unwrap_or(source))?;
    if text.len() > 8192 || text.lines().count() > 65 {
        return Err(Error::Bounds);
    }
    let full = diagram(&text);
    let summary = full.get("edges").and_then(Value::as_array).map_or_else(
        || "Check flowchart".into(),
        |edges| format!("Edges {}", edges.len()),
    );
    Ok(Projection {
        body: Value::String(text),
        full,
        summary,
    })
}
