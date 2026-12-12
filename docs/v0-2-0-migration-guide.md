# Migration guide: v0.1.0 to v0.2.0

## Who should read this

This guide covers the proposed next minor release. Workspace components that
exchange retained pages can adopt Lapidary scene documents. Existing callers
need no changes.

## Impact at a glance

| Change                            | Obligation |
| --------------------------------- | ---------- |
| Exchange a page as version 1 JSON | Optional   |

## 1. Exchange a page

Follow the [scene exchange example](users-guide.md#exchange-a-lapidary-scene)
to encode and decode a page. Keep persisted application documents separate.
When a newer producer sends version 2, the reader reports
`unsupported scene version 2`. Request a
[version 1 document](lapidary-scene-document-v1.md) from that producer.

## Migration checklist

- [ ] If adopting scene exchange, round-trip a representative page and check
  that the receiver handles unsupported versions.
