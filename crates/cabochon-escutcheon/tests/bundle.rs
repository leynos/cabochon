//! Exercise resolved messages, icon paths, failure locations and the checker.

use cabochon_escutcheon::*;
use cabochon_lapidary::{
    Emu,
    scene::{FillRule, Segment, TextDirection},
};
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::{fixture, rstest};

type Error = Box<dyn std::error::Error>;
const MANIFEST: &str = include_str!("../../cabochon-hello-window/resources/hello.escutcheon.kdl");
const STRINGS: &str = include_str!("../../cabochon-hello-window/resources/locales/en-GB/hello.ftl");
const ICON: &str = include_str!("../../cabochon-hello-window/resources/icons/hello.svg");

/// Collect an embedded bundle with a deliberately incomplete translation.
fn embedded(messages: &str, svg: &str) -> Result<MemorySource, ResourceReadError> {
    Ok(MemorySource::new([
        (
            ResourcePath::new("hello.escutcheon.kdl")?,
            MANIFEST.to_owned(),
        ),
        (
            ResourcePath::new("locales/en-GB/hello.ftl")?,
            messages.to_owned(),
        ),
        (
            ResourcePath::new("locales/fr/hello.ftl")?,
            "file = Fichier".into(),
        ),
        (ResourcePath::new("icons/hello.svg")?, svg.to_owned()),
    ]))
}

#[fixture]
fn source() -> Result<MemorySource, ResourceReadError> {
    let messages = STRINGS;
    embedded(messages, ICON)
}

/// Preserve independent diagnostic classes on the error path.
fn errors(source: &dyn ResourceSource) -> Result<CompileDiagnostics, Error> {
    match compile(source, &LocaleChain::new(&[])?) {
        Ok(_) => Err("invalid bundle compiled".into()),
        Err(issues) => Ok(issues),
    }
}

#[rstest]
#[case("fr","file",("Fichier",false))]
#[case("fr","about-title",("About Hello",true))]
#[case("de","file",("File",true))]
#[case("en-GB","help",("Help",false))]
fn fallback(
    source: Result<MemorySource, ResourceReadError>,
    #[case] tag: &str,
    #[case] key: &str,
    #[case] (value, fallback): (&str, bool),
) -> Result<(), Error> {
    let model = compile(&source?, &LocaleChain::new(&[tag])?)?;
    let rendered = model.lookup(&StringKey(key.into()), &MessageArgs::new())?;
    assert_eq!(rendered.text, value, "wrong translation");
    assert_eq!(rendered.fallback, fallback, "fallback flag");
    assert_eq!(model.locale_count(), 2, "translation count");
    Ok(())
}

#[rstest]
#[case("ar-XB", TextDirection::Rtl)]
#[case("en-XA", TextDirection::Ltr)]
fn pseudo(
    source: Result<MemorySource, ResourceReadError>,
    #[case] tag: &str,
    #[case] expected: TextDirection,
) -> Result<(), Error> {
    let model = compile(&source?, &LocaleChain::new(&[tag])?)?;
    let args = MessageArgs::from([("time".into(), "Tuesday".into())]);
    let msg = StringKey("last-export".into());
    let rendered = model.lookup(&msg, &args)?;
    assert_eq!(model.direction(), expected, "direction");
    assert_eq!(
        rendered.text.contains("\u{2068}Tuesday\u{2069}"),
        true,
        "lost isolated placeholder"
    );
    assert_eq!(
        rendered.text.contains("Greeting"),
        false,
        "literal unchanged"
    );
    assert_eq!(
        model.lookup(&msg, &MessageArgs::new()),
        Err(LookupError::Format),
        "missing variable"
    );
    assert_eq!(
        model.lookup(&StringKey("absent".into()), &args),
        Err(LookupError::Missing),
        "missing message"
    );
    Ok(())
}

#[rstest]
fn directory_matches_embedded(
    source: Result<MemorySource, ResourceReadError>,
) -> Result<(), Error> {
    let chain = LocaleChain::new(&["fr-CA", "fr", "fr", "en-GB"])?;
    let a = compile(&source?, &chain)?;
    let b = compile(
        &DirectorySource::open("../cabochon-hello-window/resources")?,
        &chain,
    )?;
    assert_eq!(
        a.declarations, b.declarations,
        "source changed declarations"
    );
    assert_eq!(a.icons, b.icons, "source changed geometry");
    let key = StringKey("file".into());
    assert_eq!(
        a.lookup(&key, &MessageArgs::new())?.text,
        "Fichier",
        "skipped middle preference"
    );
    assert_eq!(
        b.lookup(&key, &MessageArgs::new())?.text,
        "File",
        "missing fallback"
    );
    Ok(())
}

#[rstest]
#[case("<text>Hi</text>")]
#[case("<script/>")]
#[case("<image href='external.png'/>")]
#[case("<path fill='url(#gradient)' d='M0 0 L2 3 Z'/>")]
#[case("<path d='M0 0 L17 6 L2 8 Z'/>")]
#[case("<path d='M-1 1 L5 5 L7 6 Z'/>")]
#[case("<path d='bad'/>")]
#[case("")]
fn reject_unsupported(#[case] child: &str) -> Result<(), Error> {
    let text = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">
{child}</svg>"#
    );
    let issues = errors(&embedded(STRINGS, &text)?)?;
    let first = issues.0.first().ok_or("no diagnostic")?;
    assert_eq!(first.code, DiagnosticCode::Icon, "wrong failure");
    assert_eq!(first.file.as_str(), "icons/hello.svg", "wrong resource");
    Ok(())
}

#[rstest]
#[case("no message", DiagnosticCode::Locale)]
#[case("title = Missing\ntitle = Duplicate", DiagnosticCode::Locale)]
#[case("title = Incomplete", DiagnosticCode::Reference)]
fn reject_catalogue(#[case] text: &str, #[case] code: DiagnosticCode) -> Result<(), Error> {
    let issues = errors(&embedded(text, ICON)?)?;
    assert_eq!(
        issues.0.first().map(|d| d.code),
        Some(code),
        "wrong failure"
    );
    Ok(())
}

#[rstest]
#[case("<svg")]
#[case("<svg xmlns='http://www.w3.org/2000/svg'/>")]
#[case("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 5000 5000'/>")]
fn reject_viewport(#[case] svg: &str) -> Result<(), Error> {
    let issues = errors(&embedded(STRINGS, svg)?)?;
    assert_eq!(
        issues.0.first().map(|d| d.code),
        Some(DiagnosticCode::Icon),
        "expected malformed icon"
    );
    Ok(())
}

#[rstest]
fn reject_locale_and_directory() -> Result<(), Error> {
    assert_eq!(
        LocaleChain::new(&["?"]),
        Err(LookupError::Locale),
        "bad locale"
    );
    assert_eq!(
        LocaleChain::new(&["en"; 17]),
        Err(LookupError::Locale),
        "unbounded preferences"
    );
    let empty = MemorySource::default();
    let file = ResourcePath::new("main.escutcheon.kdl")?;
    let second = ResourcePath::new("second.escutcheon.kdl")?;
    let entry = (file, "escutcheon version=1".to_owned());
    let missing = MemorySource::new([entry.clone()]);
    let duplicate = MemorySource::new([entry.clone(), (second, String::new())]);
    let reserved = MemorySource::new([
        entry,
        (ResourcePath::new("locales/en-XA/main.ftl")?, String::new()),
    ]);
    for source in [empty, missing, duplicate, reserved] {
        assert_eq!(errors(&source)?.0.len(), 1, "missing directory diagnostic");
    }
    Ok(())
}

#[rstest]
#[case(&["../cabochon-hello-window/resources"],true,"ok: 9 commands, 3 menus")]
#[case(&["../cabochon-hello-window/resources","--locale","ar-XB"],true,"1 icon")]
#[case(&["tests/fixtures/broken/dangling-command"],false,"test.escutcheon.kdl:3:10 Reference unknown resource file.frobnicate")]
#[case(&[],false,"usage:")]
fn checker(
    #[case] args: &[&str],
    #[case] valid: bool,
    #[case] fragment: &str,
) -> Result<(), Error> {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_escutcheon-check"))
        .args(args)
        .output()?;
    assert_eq!(out.status.success(), valid, "checker status");
    let text = String::from_utf8(if valid { out.stdout } else { out.stderr })?;
    assert_eq!(
        text.contains(fragment),
        true,
        "expected {fragment} in {text}"
    );
    Ok(())
}

proptest! {
    #[test]
    fn svg_geometry(x in 1i32..15,even in any::<bool>()){
        let rule=if even{"evenodd"}else{"nonzero"};
        let svg=format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path fill-rule="{rule}" d="M{x} 1 L15 1 Q14 5 15 9 C10 15 5 12 1 9 Z"/></svg>"#);
        let app=embedded(STRINGS,&svg).map_err(|_|TestCaseError::fail("fixture"))?;
        let chain=LocaleChain::new(&[]).map_err(|_|TestCaseError::fail("chain"))?;
        let model=compile(&app,&chain).map_err(|e|TestCaseError::fail(e.to_string()))?;
        let path=model.icons.values().next().and_then(|icon|icon.paths.first()).ok_or_else(||TestCaseError::fail("missing icon path"))?;
        prop_assert_eq!(path.rule,if even{FillRule::EvenOdd}else{FillRule::NonZero});
        let Some(Segment::Move(p))=path.segments.first() else{return Err(TestCaseError::fail("lost vertex"));};
        prop_assert_eq!(p.x,Emu::from(x*9525));
        prop_assert_eq!(path.segments.len(),5);
    }
}

#[rstest]
fn bounded_assets() -> Result<(), Error> {
    let mut manifest = String::from("escutcheon version=1\n");
    for id in 0..65 {
        use std::fmt::Write;
        writeln!(manifest, "icon asset{id} src=\"icons/test.svg\"")?;
    }
    let entry = (ResourcePath::new("hello.escutcheon.kdl")?, manifest);
    let english = (
        ResourcePath::new("locales/en-GB/hello.ftl")?,
        STRINGS.into(),
    );
    let too_many = MemorySource::new([entry.clone(), english.clone()]);
    assert_eq!(
        errors(&too_many)?.0.first().map(|d| d.message.as_str()),
        Some("too many icons"),
        "icon budget"
    );
    let mut files = vec![entry, english];
    for i in 0..32 {
        files.push((
            ResourcePath::new(&format!("locales/t-{i}/hello.ftl"))?,
            String::new(),
        ));
    }
    let excess = MemorySource::new(files);
    assert_eq!(
        errors(&excess)?.0.first().map(|d| d.file.as_str()),
        Some("locales"),
        "locale budget"
    );
    Ok(())
}

#[path = "bundle/messages.rs"]
mod messages;

#[rstest]
#[case("locales/not_a_tag/main.ftl")]
#[case("locales/en-GB/other.ftl")]
fn invalid_translation_source(#[case] name: &str) -> Result<(), Error> {
    let source = MemorySource::new([
        (
            ResourcePath::new("main.escutcheon.kdl")?,
            "escutcheon version=1".to_owned(),
        ),
        (ResourcePath::new(name)?, STRINGS.into()),
    ]);
    let issues = errors(&source)?;
    assert_eq!(
        issues.0.first().map(|d| d.code),
        Some(DiagnosticCode::Source),
        "missing translation diagnosis"
    );
    Ok(())
}

#[rstest]
fn translated_view_box() -> Result<(), Error> {
    let icon = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="10 10 16 16"><path d="M11 11 L20 11 L20 20 Z"/></svg>"#;
    let model = compile(&embedded(STRINGS, icon)?, &LocaleChain::new(&[])?)?;
    let first = model
        .icons
        .values()
        .next()
        .and_then(|i| i.paths.first())
        .and_then(|p| p.segments.first());
    let Some(Segment::Move(point)) = first else {
        return Err("missing contour".into());
    };
    assert_eq!(point.x, Emu::from(9525), "lost viewport origin");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn invalid_argument() -> Result<(), Error> {
    use std::os::unix::ffi::OsStrExt;
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_escutcheon-check"))
        .arg(std::ffi::OsStr::from_bytes(&[255]))
        .output()?;
    assert_eq!(output.status.success(), false, "accepted non UTF-8 path");
    assert_eq!(
        String::from_utf8(output.stderr)?.contains("invalid UTF-8 argument"),
        true,
        "argument failure"
    );
    Ok(())
}
