//! Treat extension CSS as untrusted. Accept a small set of non-loading
//! declarations and inspect nested tokens explicitly. A textual URL blacklist
//! would miss escapes, imports, image-set strings and substitutions.
use cssparser::{ParseError, Parser, Token};

type Error = ParseError<&'static str>;

pub(super) fn validate(css: &str) -> Result<(), String> {
    if css.contains(['\\', '@', '<', '\0']) {
        return Err("CSS escapes, at-rules and markup are unsupported.".into());
    }
    let mut input = Parser::new(css);
    if input.is_exhausted() {
        return Err("The stylesheet is empty.".into());
    }
    while !input.is_exhausted() {
        if let Err(error) = rule(&mut input) {
            return Err(format!(
                "CSS line {}: {error}.",
                input.current_source_location().line + 1
            ));
        }
    }
    if input.current_source_map_url().is_some() || input.current_source_url().is_some() {
        return Err("External stylesheet metadata is unsupported.".into());
    }
    Ok(())
}

fn rule(input: &mut Parser<'_>) -> Result<(), Error> {
    let start = input.position();
    let mut selector = false;
    loop {
        match input.next()? {
            Token::CurlyBracketBlock if selector => {
                input.parse_nested_block(declarations)?;
                if !input.slice_from(start).ends_with('}') {
                    return Err(Error::custom("unclosed style rule"));
                }
                return Ok(());
            },
            Token::Ident(_)
            | Token::IDHash(_)
            | Token::Colon
            | Token::Comma
            | Token::Delim('.' | '*' | '>' | '+' | '~') => {},
            Token::SquareBracketBlock => input.parse_nested_block(|attr| {
                while !attr.is_exhausted() {
                    match attr.next()? {
                        Token::Ident(_)
                        | Token::QuotedString(_)
                        | Token::Delim('=')
                        | Token::IncludeMatch
                        | Token::DashMatch
                        | Token::PrefixMatch
                        | Token::SuffixMatch
                        | Token::SubstringMatch => {},
                        _ => return Err(Error::custom("unsupported attribute selector")),
                    }
                }
                Ok(())
            })?,
            _ => return Err(Error::custom("use simple selectors without functions")),
        }
        selector = true;
    }
}

fn declarations(input: &mut Parser<'_>) -> Result<(), Error> {
    while !input.is_exhausted() {
        if input.try_parse(Parser::expect_semicolon).is_ok() {
            continue;
        }
        let property = input.expect_ident()?.to_ascii_lowercase();
        if !matches!(
            property.as_str(),
            "display"
                | "visibility"
                | "opacity"
                | "color"
                | "background-color"
                | "border-color"
                | "border-width"
                | "border-style"
                | "border-radius"
                | "font-size"
                | "font-weight"
                | "font-style"
                | "line-height"
                | "text-align"
                | "text-decoration"
                | "letter-spacing"
                | "word-spacing"
                | "white-space"
                | "margin"
                | "margin-left"
                | "margin-right"
                | "margin-top"
                | "margin-bottom"
                | "padding"
                | "padding-left"
                | "padding-right"
                | "padding-top"
                | "padding-bottom"
                | "width"
                | "min-width"
                | "max-width"
                | "height"
                | "min-height"
                | "max-height"
                | "overflow"
        ) {
            return Err(Error::custom(
                "unsupported property, use basic layout, colour or text styles",
            ));
        }
        input.expect_colon()?;
        let mut value = false;
        while !input.is_exhausted() {
            match input.next()? {
                Token::Semicolon => break,
                Token::Ident(_)
                | Token::Hash(_)
                | Token::IDHash(_)
                | Token::Number { .. }
                | Token::Percentage { .. }
                | Token::Dimension { .. }
                | Token::Delim('!') => {},
                Token::Function(name)
                    if matches!(name.as_ref(), "rgb" | "rgba" | "hsl" | "hsla") =>
                {
                    input.parse_nested_block(|color| {
                        while !color.is_exhausted() {
                            match color.next()? {
                                Token::Number { .. }
                                | Token::Percentage { .. }
                                | Token::Comma
                                | Token::Delim('/') => {},
                                _ => return Err(Error::custom("use numeric colour components")),
                            }
                        }
                        Ok(())
                    })?;
                },
                _ => {
                    return Err(Error::custom(
                        "resource loads, variables and nested rules are unsupported",
                    ));
                },
            }
            value = true;
        }
        if !value {
            return Err(Error::custom("empty property value"));
        }
    }
    Ok(())
}
