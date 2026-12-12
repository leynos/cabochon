//! Parse the complete script before dispatching any event.

use cabochon_clerestory::{Element, ImeEvent, Input as Event};
use chumsky::{error::Simple, prelude::*};
use logos::Logos;

use crate::Error;

/// Each instruction occupies one line. Arguments may be quoted.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Logos)]
#[logos(skip r"[ \t]+")]
enum Token<'a> {
    /// Command or single argument.
    #[regex(r#"[^" \t\r\n]+"#)]
    Word(&'a str),
    /// Literal text including spaces.
    #[regex(r#""[^"\r\n]*""#, |lex| lex.slice().trim_matches('"'))]
    Text(&'a str),
}

/// Convert at most 256 input lines and report the first offending line.
pub(super) fn parse(source: &str) -> Result<Vec<Event>, Error> {
    if source.lines().count() > 256 {
        return Err("script exceeds 256 lines".into());
    }
    let mut events = Vec::new();
    for (index, line) in source.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let input =
            instruction(line).ok_or_else(|| format!("invalid script line {}", index + 1))?;
        events.push(input);
    }
    Ok(events)
}

/// Parse one event. Menu and item indices start at zero.
fn instruction(line: &str) -> Option<Event> {
    use Token::{Text, Word};
    let tokens = Token::lexer(line)
        .take(4)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let value = select! {Word(s)|Text(s)=>s};
    let index =
        value.try_map(|s: &str, span| s.parse::<usize>().map_err(|_| Simple::new(None, span)));
    let grammar = choice((
        just::<_, _, extra::Err<Simple<'_, Token<'_>>>>(Word("key"))
            .ignore_then(value)
            .map(|key| Event::Key(key.to_owned(), None)),
        just(Word("text"))
            .ignore_then(value)
            .map(|s| Event::Text(s.to_owned())),
        just(Word("menu")).ignore_then(index).map(Event::Menu),
        just(Word("item"))
            .ignore_then(index)
            .then(index)
            .map(|(i, j)| Event::Activate(Element::Item(i, j))),
        just(Word("ime-on")).to(Event::Ime(ImeEvent::Enabled)),
        just(Word("ime-off")).to(Event::Ime(ImeEvent::Disabled)),
        just(Word("preedit"))
            .ignore_then(value)
            .map(|s| Event::Ime(ImeEvent::Preedit(s.to_owned(), s.len()))),
        just(Word("commit"))
            .ignore_then(value)
            .map(|s| Event::Ime(ImeEvent::Commit(s.to_owned()))),
        just(Word("close")).to(Event::Close),
    ));
    grammar.parse(tokens.as_slice()).into_result().ok()
}
