//! Validate application declarations and reject structural ambiguities.

use cabochon_escutcheon::*;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::{fixture, rstest};

type Error = Box<dyn std::error::Error>;

/// Shared fixture also consumed by the checker and hosted sample.
const HELLO: &str = include_str!("../../cabochon-hello-window/resources/hello.escutcheon.kdl");

#[fixture]
fn path() -> Result<ResourcePath, ResourceReadError> {
    let file = "hello.escutcheon.kdl";
    ResourcePath::new(file)
}

#[rstest]
fn reads_both_sources(path: Result<ResourcePath, ResourceReadError>) -> Result<(), Error> {
    let key = path?;
    let ram = MemorySource::new([
        (key.clone(), HELLO.into()),
        (ResourcePath::new("icons/hello.svg")?, String::new()),
    ]);
    let disk = DirectorySource::open("../cabochon-hello-window/resources")?;
    let a = parse_manifest(&key, &ram.read(&key)?)?;
    let b = parse_manifest(&key, &disk.read(&key)?)?;
    assert_eq!(a, b, "source adapter changed meaning");
    assert_eq!(a.commands.len(), 9, "expected all application commands");
    let icons = ResourcePath::new("icons")?;
    assert_eq!(
        ram.list(&icons)?,
        disk.list(&icons)?,
        "icon listings differ"
    );
    assert_eq!(
        disk.list(&ResourcePath::default())?.len(),
        3,
        "bundle directories"
    );
    assert_eq!(
        ram.list(&ResourcePath::default())?.len(),
        2,
        "embedded directories"
    );
    Ok(())
}

#[rstest]
#[case("", DiagnosticCode::Version)]
#[case("escutcheon version=2", DiagnosticCode::Version)]
#[case("escutcheon version=1 {", DiagnosticCode::Syntax)]
fn bad_header(
    path: Result<ResourcePath, ResourceReadError>,
    #[case] text: &str,
    #[case] code: DiagnosticCode,
) -> Result<(), Error> {
    let failure = parse_manifest(&path?, text).expect_err("accepted invalid schema");
    assert_eq!(failure.0.first().map(|d| d.code), Some(code), "wrong cause");
    Ok(())
}

#[rstest]
#[case("command x label=a shortcut=\"Ctrl+Q,Control+q\"")]
#[case("command x label=a shortcut=\"Ctrl+Q\"\ncommand y label=b shortcut=\"ctrl+q\"")]
#[case("command x label=a shortcut=\"Ctrl+Ctrl+Q\"")]
#[case("command x label=a enabled=1")]
#[case("command x label=1")]
#[case("command x label=a label=b")]
#[case("command x")]
#[case("command x label=a { item }")]
#[case("command \"dialog.ok\" label=a")]
#[case("command")]
#[case("unknown x")]
#[case("window w title=t {}")]
#[case("inspector i title=t {}")]
#[case("command x label=a shortcut=\"Foo+Q\"")]
#[case("window w title=t menu=gone { label text=t }")]
#[case(
    "menu-bar { menu label=a { item command=\"dialog.ok\" } }\nwindow w title=t menu=main \
     inspector=missing { spacer }"
)]
#[case("icon bad src=\"icons/../jump.svg\"")]
#[case("command x label=a icon=missing")]
#[case("menu-bar { other }")]
#[case("menu-bar { menu label=m }")]
#[case("menu-bar { menu label=m { wrong command=no } }")]
#[case("dialog x title=t kind=other")]
#[case("dialog x title=t kind=alert")]
#[case("dialog x title=t kind=alert { strange }")]
#[case("inspector x title=t { property-row label=a }")]
#[case("inspector x title=t { text-field property=p }")]
#[case("inspector x title=t { row align=unknown }")]
#[case("dialog x kind=confirm title=t { button command=\"dialog.ok\" cancel=#true default=#true }")]
#[case("(bad)command x label=a")]
fn malformed(
    path: Result<ResourcePath, ResourceReadError>,
    #[case] body: &str,
) -> Result<(), Error> {
    let input = format!("escutcheon version=1\n{body}");
    let errors = parse_manifest(&path?, &input).expect_err("invalid input compiled");
    if errors.0.is_empty() {
        return Err("no diagnostic".into());
    }
    Ok(())
}

#[rstest]
fn valid_forward_references(path: Result<ResourcePath, ResourceReadError>) -> Result<(), Error> {
    let text = r#"escutcheon version=1
menu-bar "tools" { menu label=tools { item command=next } }
dialog "notice" title=t kind="alert" { button command="dialog.ok" }
dialog confirm title=t kind="confirm" {
    row align="centre" {
        separator
        spacer
        button command="dialog.cancel" cancel=#true
    }
}
command next label=next shortcut="shift+CTRL+N,Meta+Alt+F24" enabled=#false
"#;
    let result = parse_manifest(&path?, text)?;
    let cmd = result.commands.values().next().ok_or("missing command")?;
    assert_eq!(cmd.shortcuts.len(), 2, "lost shortcut");
    assert_eq!(cmd.enabled_by_default, false, "wrong initial state");
    Ok(())
}

#[rstest]
fn diagnostics(path: Result<ResourcePath, ResourceReadError>) -> Result<(), Error> {
    let text = concat!(
        "escutcheon version=1\n",
        "menu-bar { menu label=file { item command=\"file.frobnicate\" } }\n",
        "command x label=x shortcut=F1\ncommand y label=y shortcut=f1"
    );
    let errors = parse_manifest(&path?, text).expect_err("missing reference accepted");
    insta::assert_snapshot!(errors.to_string(),@r"
    hello.escutcheon.kdl:2:35 Reference unknown resource file.frobnicate
    hello.escutcheon.kdl:4:19 Duplicate F1 first bound at 3:19
    ");
    Ok(())
}

#[rstest]
fn reject_resource_limits(path: Result<ResourcePath, ResourceReadError>) -> Result<(), Error> {
    let key = path?;
    let text = "x".repeat(262_145);
    let ram = MemorySource::new([(key.clone(), text.clone())]);
    assert_eq!(
        parse_manifest(&key, &text)
            .expect_err("no byte limit")
            .0
            .len(),
        1,
        "limit diagnostic"
    );
    if !matches!(ram.read(&key), Err(ResourceReadError::Limit)) {
        return Err("no byte limit".into());
    }
    let nested = format!(
        "escutcheon version=1\ninspector x title=t {{ {} spacer {} }}",
        "column { ".repeat(17),
        "} ".repeat(17)
    );
    let error = parse_manifest(&key, &nested).expect_err("deep control tree");
    assert_eq!(
        error.0.first().map(|d| d.code),
        Some(DiagnosticCode::Source),
        "depth limit"
    );
    Ok(())
}

#[rstest]
#[case("Ctrl+Й", Some("Ctrl+Q"), true)]
#[case("Control+q", None, true)]
#[case("Ctrl+Q", Some("Ctrl+Q"), true)]
#[case("Ctrl+W", None, false)]
fn fallback(#[case] event: &str, #[case] latin: Option<&str>, #[case] expected: bool) {
    let quit = Shortcut::parse("Ctrl+Q").expect("quit shortcut");
    assert_eq!(quit.matches(event, latin), expected, "layout fallback");
}

#[rstest]
#[case("../name")]
#[case("/root")]
#[case("a//b")]
#[case("a\\b")]
#[case("x:y")]
#[case(".")]
fn reject_paths(#[case] path: &str) {
    assert!(ResourcePath::new(path).is_err(), "accepted {path}");
}

proptest! {
    #[test]
    fn canonical_chord(key in "[a-z0-9]",prefix in prop_oneof![Just("shift+control"),Just("Alt"),Just("Meta")]){
        let chord=Shortcut::parse(&format!("{prefix}+{key}")).map_err(|_|TestCaseError::fail("valid chord"))?;
        prop_assert_eq!(Shortcut::parse(&chord.to_string()),Ok(chord));
    }

    #[test]
    fn missing_target(id in "unknown[a-z]{1,12}"){
        let name=ResourcePath::new("page.kdl").map_err(|_|TestCaseError::fail("resource path"))?;
        let text=HELLO.replacen("item command=\"app.quit\"",&format!("item command=\"{id}\""),1);
        let error=parse_manifest(&name,&text).expect_err("dangling reference accepted");
        prop_assert_eq!(error.0.len(),1);
        prop_assert!(error.to_string().contains(&id));
    }
}

#[rstest]
fn source_failures() -> Result<(), Error> {
    let disk = DirectorySource::open("../cabochon-hello-window/resources")?;
    let ram = MemorySource::default();
    let absent = ResourcePath::new("no.ftl")?;
    for source in [&disk as &dyn ResourceSource, &ram] {
        if !matches!(source.read(&absent), Err(ResourceReadError::Io(_))) {
            return Err("missing file not reported".into());
        }
    }
    if !matches!(
        disk.read(&ResourcePath::new("icons")?),
        Err(ResourceReadError::Invalid)
    ) {
        return Err("read directory".into());
    }
    let entries = (0..257)
        .map(|i| Ok((ResourcePath::new(&format!("key-{i}"))?, String::new())))
        .collect::<Result<Vec<_>, ResourceReadError>>()?;
    let large = MemorySource::new(entries);
    if !matches!(
        large.list(&ResourcePath::default()),
        Err(ResourceReadError::Limit)
    ) {
        return Err("unbounded listing".into());
    }
    Ok(())
}

#[rstest]
fn bounded_diagnostics(path: Result<ResourcePath, ResourceReadError>) -> Result<(), Error> {
    let text = format!("escutcheon version=1\n{}", "unknown x\n".repeat(150));
    let issues = parse_manifest(&path?, &text).expect_err("accepted unknown nodes");
    assert_eq!(issues.0.len(), 128, "diagnostics exceeded capacity");
    Ok(())
}

#[rstest]
fn directory_limits() -> Result<(), Error> {
    use cap_std::{ambient_authority, fs_utf8::Dir};
    let temp = tempfile::tempdir()?;
    let root = camino::Utf8Path::from_path(temp.path()).ok_or("temp path")?;
    let dir = Dir::open_ambient_dir(root, ambient_authority())?;
    let source = DirectorySource::open(root.as_str())?;
    let path = ResourcePath::default();
    #[cfg(unix)]
    {
        dir.symlink("absent", "link")?;
        if !matches!(source.list(&path), Err(ResourceReadError::Invalid)) {
            return Err("accepted symlink".into());
        }
        dir.remove_file("link")?;
    }
    for i in 0..256 {
        dir.write(format!("file-{i}"), "")?;
    }
    assert_eq!(source.list(&path)?.len(), 256, "inclusive limit");
    dir.write("extra", "")?;
    if !matches!(source.list(&path), Err(ResourceReadError::Limit)) {
        return Err("accepted large directory".into());
    }
    Ok(())
}
