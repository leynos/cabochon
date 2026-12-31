//! Bounded declaration grammars for the comparison, with byte offsets.

use chumsky::prelude::*;
use logos::Logos;

use super::{Definition, Presentation};

/// Distinct punctuation keeps Objective Rust parameter lists unambiguous.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Logos)]
#[logos(skip r"[ \n\r\t]+")]
enum Lexeme<'src> {
    #[regex(r"@?[A-Za-z][A-Za-z0-9_.]*")]
    Word(&'src str),
    #[regex(r"[0-9]+", |lex| lex.slice().parse::<u32>().ok())]
    Number(u32),
    #[regex(r"[:();/\-]", |lex| lex.slice().chars().next())]
    Mark(char),
}

/// Source location for rejection, including an unexpected end of input.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
#[error("{category} at byte {offset}")]
pub(super) struct Diagnostic {
    /// Stable description that omits the source text.
    category: &'static str,
    /// Zero-based byte index.
    offset: usize,
}

/// Parse static examples because linked registrations have static names.
pub(super) fn parse(source: &'static str) -> Result<Definition, Diagnostic> {
    if source.len() > 4096 {
        return Err(Diagnostic {
            category: "source too long",
            offset: 4096,
        });
    }
    let (tokens, offsets): (Vec<_>, Vec<_>) = Lexeme::lexer(source)
        .spanned()
        .map(|(item, span)| {
            item.map(|t| (t, span.start)).map_err(|()| Diagnostic {
                category: "invalid token",
                offset: span.start,
            })
        })
        .collect::<Result<_, _>>()?;
    grammar()
        .parse(tokens.as_slice())
        .into_result()
        .map_err(|errors| {
            let offset = errors
                .first()
                .and_then(|error| offsets.get(error.span().start))
                .copied()
                .unwrap_or(source.len());
            Diagnostic {
                category: "invalid declaration",
                offset,
            }
        })
}

/// Both grammars produce the same linked descriptor.
fn grammar<'a>()
-> impl Parser<'a, &'a [Lexeme<'static>], Definition, extra::Err<Simple<'a, Lexeme<'static>>>> {
    use Lexeme::{Mark, Word};
    let id = select! {Word(name)=>name};
    let number = select! {Lexeme::Number(n)=>n};
    let view = id
        .then(id)
        .then(number)
        .then_ignore(just(Mark('/')))
        .then(number)
        .map(|(((name, code), n), d)| Presentation::new(name, code, n, d));
    let compact = just(Word("provider"))
        .ignore_then(id)
        .then(id)
        .then_ignore(just(Word("read")))
        .then(id)
        .then_ignore(just(Word("write")))
        .then(id)
        .then(
            just(Word("view"))
                .ignore_then(view)
                .repeated()
                .at_least(1)
                .collect::<Vec<_>>(),
        );
    let currency = just(Word("Currency")).delimited_by(just(Mark('(')), just(Mark(')')));
    let unit = just(Word("Unit")).delimited_by(just(Mark('(')), just(Mark(')')));
    let terminator = just(Mark(';'));
    let objective = just(Word("@implementation"))
        .ignore_then(id)
        .then_ignore(just(Mark(':')))
        .then(id)
        .then_ignore(just(Mark('-')))
        .then_ignore(currency)
        .then(id)
        .then_ignore(terminator)
        .then_ignore(just(Mark('-')))
        .then_ignore(unit)
        .then(id)
        .then_ignore(just(Mark(':')))
        .then_ignore(currency)
        .then_ignore(just(Word("value")))
        .then_ignore(terminator)
        .then(
            just(Word("@view"))
                .ignore_then(view)
                .then_ignore(terminator)
                .repeated()
                .at_least(1)
                .collect::<Vec<_>>(),
        )
        .then_ignore(just(Word("@end")));
    compact
        .or(objective)
        .map(|((((provider, base), read), write), views)| Definition {
            dynamic: None,
            provider,
            base,
            read,
            write,
            views,
        })
}
