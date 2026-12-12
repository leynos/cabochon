//! Checked arithmetic over one addressed value or a pair of addressed values.
use chumsky::prelude::*;
use logos::Logos;

use crate::{Error, Result};

/// Only declared operands and arithmetic operators are executable.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Logos)]
#[logos(skip r"[ \t]+")]
enum Lexeme {
    /// First selected operand.
    #[token("a")]
    First,
    /// Second selected operand.
    #[token("b")]
    Second,
    /// Same-unit addition.
    #[token("+")]
    Plus,
    /// Same-unit subtraction.
    #[token("-")]
    Minus,
    /// Scale by an integer.
    #[token("*")]
    Times,
    /// Nonnegative scalar multiplier.
    #[regex("[0-9]+", |lex| lex.slice().parse::<i64>().ok())]
    Factor(i64),
}

/// A value must keep its unit throughout the operation.
#[derive(Clone, Copy)]
pub(super) enum Formula {
    /// Copy one number unchanged.
    Identity,
    /// A dimensionless integer multiplier.
    Scale(i64),
    /// Sum two like units.
    Add,
    /// Subtract two like units.
    Subtract,
}
impl Formula {
    /// Reject trailing tokens and unused dependencies.
    pub fn parse(text: &str, count: usize) -> Result<Self> {
        use Lexeme::{Factor, First, Minus, Plus, Second, Times};
        if text.len() > 64 {
            return Err(Error::Invalid);
        }
        let tokens = Lexeme::lexer(text)
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|()| Error::Invalid)?;
        let grammar = just::<_, _, extra::Err<Simple<'_, Lexeme>>>(First).ignore_then(choice((
            just(Plus).then(just(Second)).to(Self::Add),
            just(Minus).then(just(Second)).to(Self::Subtract),
            just(Times)
                .ignore_then(select! {Factor(x)=>x})
                .map(Self::Scale),
            empty().to(Self::Identity),
        )));
        let result = grammar
            .parse(tokens.as_slice())
            .into_result()
            .map_err(|_| Error::Invalid)?;
        let required = if matches!(result, Self::Add | Self::Subtract) {
            2
        } else {
            1
        };
        if count != required {
            return Err(Error::Invalid);
        }
        Ok(result)
    }

    /// Never round a minor unit or wrap an overflowing integer.
    pub fn apply(self, operands: &[i64]) -> Result<i64> {
        match (self, operands) {
            (Self::Identity, [x]) => Some(*x),
            (Self::Scale(k), [x]) => x.checked_mul(k),
            (Self::Add, [x, y]) => x.checked_add(*y),
            (Self::Subtract, [x, y]) => x.checked_sub(*y),
            _ => None,
        }
        .ok_or(Error::Bounds)
    }
}

#[cfg(test)]
mod tests {
    //! Compare parsed arithmetic with a wider independent oracle.
    use proptest::prelude::*;

    use super::Formula;

    #[rstest::rstest]
    fn missing_operand() {
        assert!(
            Formula::Add.apply(&[1]).is_err(),
            "missing second operand must fail"
        );
    }

    proptest! {
        #[test]
        fn checked_sum(a:i64,b:i64) {
            let sum=i128::from(a)+i128::from(b);
            let actual=Formula::parse("a + b",2).and_then(|f|f.apply(&[a,b]));
            prop_assert_eq!(actual.ok(),i64::try_from(sum).ok());
        }
    }
}
