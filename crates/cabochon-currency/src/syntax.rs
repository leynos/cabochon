//! Bounded, non-executable selector declarations borrowed only during parsing.
use chumsky::prelude::*;
use logos::Logos;

use super::{Definition, Error, Presentation};

/// Roles define the complete signatures. A view rate has exactly one slash.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Logos)]
#[logos(skip r"[ \n\r\t]+")]
enum Lexeme<'src> {
    /// Keyword or identifier.
    #[regex(r"[A-Za-z][A-Za-z0-9_.-]*")]
    Word(&'src str),
    /// Positive rate component.
    #[regex(r"[0-9]+", |lex| lex.slice().parse::<u32>().ok())]
    Number(u32),
    /// Rational rate separator.
    #[token("/")]
    Slash,
}

/// Bound storage before tokenization and retain byte positions for diagnostics.
pub(super) fn parse(source: &str) -> Result<Definition, Error> {
    if source.len() > 4096 {
        return Err(Error::Syntax(4096));
    }
    let (tokens, offsets): (Vec<_>, Vec<_>) = Lexeme::lexer(source)
        .spanned()
        .map(|(item, span)| {
            item.map(|t| (t, span.start))
                .map_err(|()| Error::Syntax(span.start))
        })
        .collect::<Result<_, _>>()?;
    grammar().parse(&tokens).into_result().map_err(|errors| {
        let position = errors
            .first()
            .and_then(|e| offsets.get(e.span().start))
            .copied();
        Error::Syntax(position.unwrap_or(source.len()))
    })?
}

/// Produce the same validated bindings as the direct Rust route.
fn grammar<'a>()
-> impl Parser<'a, &'a [Lexeme<'a>], Result<Definition, Error>, extra::Err<Simple<'a, Lexeme<'a>>>>
{
    use Lexeme::{Number, Slash, Word};
    let id = select! {Word(name)=>name};
    let number = select! {Number(n)=>n};
    let view = just(Word("view"))
        .ignore_then(id)
        .then(id)
        .then(number)
        .then_ignore(just(Slash))
        .then(number)
        .map(|(((name, code), n), d)| Presentation::new(name, code, n, d));
    just(Word("provider"))
        .ignore_then(id)
        .then(id)
        .then_ignore(just(Word("read")))
        .then(id)
        .then_ignore(just(Word("write")))
        .then(id)
        .then(view.repeated().at_least(1).at_most(32).collect::<Vec<_>>())
        .map(|((((provider, base), read), write), views)| {
            Definition::new(
                provider,
                base,
                (read, write),
                views.into_iter().collect::<Result<_, _>>()?,
            )
        })
}
