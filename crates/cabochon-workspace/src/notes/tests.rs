//! Reject forged identities, bad history, and out-of-range presentation data.
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::rstest;

use super::*;

#[rstest]
fn corrupt_body() -> Result<()> {
    let mut p = Project::default();
    let (id, batch) = create(&p, String::new(), "Note".into(), "original".into())?;
    p.publish(&batch)?;
    let head = p.head(id.0).ok_or(Error::Missing)?;
    let mut entry = Placement {
        id: Key(fresh()?),
        source: id,
        width: 80,
        view: "full".into(),
        pin: Some(wire::token(fresh()?)),
    };
    assert_eq!(
        entry.resolve(&p, &[]),
        json!({"state":"unavailable"}),
        "unknown pin"
    );
    entry.pin = Some("bad".into());
    assert_eq!(
        entry.resolve(&p, &[]),
        json!({"state":"malformed"}),
        "invalid pin"
    );
    entry.pin = None;
    let forged = Body {
        provider: NOTE,
        links: vec![],
        content: &json!({"other":true}),
    }
    .edit(id, Some(head))?;
    p.publish(&Batch::new(vec![forged]))?;
    assert_eq!(
        entry.resolve(&p, &[]),
        json!({"state":"malformed"}),
        "decode failure"
    );
    assert_eq!(
        matches!(
            wire::read::<Value>(&p, id, head, INDEX),
            Err(Error::Invalid)
        ),
        true,
        "wrong contract"
    );
    Ok(())
}

#[rstest]
fn ancestry() -> Result<()> {
    let mut project = Project::default();
    let (id, batch) = create(&project, String::new(), "Note".into(), "v1".into())?;
    project.publish(&batch)?;
    let head = project.head(id.0).ok_or(Error::Missing)?;
    let mut note: Note = wire::read(&project, id, head, NOTE)?;
    note.previous = Some(wire::token(fresh()?));
    assert_eq!(
        matches!(undo(&project, id, head, &note), Err(Error::History)),
        true,
        "foreign cursor"
    );
    note.location.id = Key(fresh()?);
    let substitution = Body {
        provider: NOTE,
        links: vec![],
        content: &note,
    }
    .edit(id, Some(head))?;
    project.publish(&Batch::new(vec![substitution]))?;
    let new_head = project.head(id.0).ok_or(Error::Missing)?;
    assert_eq!(
        matches!(
            edit(
                &project,
                id,
                new_head,
                Change::Text {
                    text: String::new()
                }
            ),
            Err(Error::Invalid)
        ),
        true,
        "foreign identity"
    );
    Ok(())
}

#[rstest]
fn limits() -> Result<()> {
    let p = Project::default();
    let entry = Entry {
        id: Key(fresh()?),
        folder: String::new(),
        title: "Title".into(),
    };
    let tree = Catalogue {
        entries: vec![entry; 257],
    };
    assert_eq!(
        matches!(tree.save(&p), Err(Error::Bounds)),
        true,
        "catalogue limit"
    );
    assert_eq!(
        matches!(
            create(&p, String::new(), "Title".into(), "a".repeat(65537)),
            Err(Error::Bounds)
        ),
        true,
        "text limit"
    );
    Ok(())
}

proptest! {
    #[test]
    fn path_components(value in "[a-zA-Z0-9]{1,80}"){
        prop_assert!(name(&value),"valid component rejected");
        let traversal=format!("../{value}");
        prop_assert!(!name(&traversal),"path accepted as name");
    }
}
