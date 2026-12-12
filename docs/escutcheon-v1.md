# Escutcheon application resources version 1

The [hello bundle](../crates/cabochon-escutcheon/tests/fixtures/hello-window)
contains a complete example. One `NAME.escutcheon.kdl` file describes the
interface. The matching base catalogue is `locales/en-GB/NAME.ftl`. Every
additional locale has a directory named by its canonical language tag.

## Declarations

Start with `escutcheon version=1` in KDL 2. An identifier starts with an ASCII
letter, contains up to 128 letters, digits, underscores, dots or hyphens, and
names one entry in its namespace. Forward references are valid. A localized
property names a Fluent message in the base catalogue. A Boolean uses `#true` or
`#false`.

- `command "app.quit" label="quit" shortcut="Ctrl+Q"` binds a command to a
  localized label. Optional properties are `tooltip`, `a11y-label`,
  `a11y-description`, `icon`, `shortcut` and the Boolean `enabled` (initially
  true). The icon names an icon declaration. The other text properties are
  localized. The shell supplies `dialog.ok`, `dialog.cancel` and `window.close`.
- `menu-bar` takes an optional identifier, defaulting to `main`. It contains
  ordered `menu` entries with a localized `label`. Each contains at least one
  `item` with a `command` identifier.
- `window "main" title="title" menu="main"` references a menu bar and can add
  an `inspector` identifier and a localized `status`.
- `inspector "info" title="details"` declares a side panel.
- `dialog "about" title="about-title" kind="about"` declares a modal panel.
  The other kinds are `alert` and `confirm`.
- `icon "hello" src="icons/hello.svg"` binds a monochrome path asset. Its SVG
  root requires a `viewBox` and permits `width` and `height`. Use filled `path`
  elements with `d`, optional hexadecimal `fill` and `fill-rule`. The active
  palette supplies the tint. All control points must fit inside the viewport.
  External references, scripts and text are unsupported.

## Layout

Windows, inspectors and dialogs have localized titles and exactly one layout
root. All controls accept localized `a11y-label` and `a11y-description`. A
`column` or `row` holds ordered controls. Rows accept `align` values `start`,
`centre` and `end`. A `property-row` has a localized `label` and contains one
`label` or `text-field`.

A `label` takes localized `text`. A `button` names a `command` and may set
either `default` or `cancel` to true. A single-line `text-field` needs a
`property` and an `a11y-label`. The remaining leaves are `separator` and
`spacer`.

## Shortcuts and translation

Separate alternative shortcuts with commas. Each chord accepts distinct `Ctrl`
(or `Control`), `Alt`, `Shift` and `Meta` modifiers, joined to a key with `+`.
Use a printable ASCII key, `F1` through `F24`, or `Space`, `Enter`, `Escape`,
`Backspace`, `Delete`, `Tab`, `Left`, `Right`, `Up`, `Down` or `Plus`.
Comparison ignores case and modifier order.

Lookup follows the host's ordered language preferences, ending with `en-GB`. A
missing translation reports fallback. A missing variable reports a formatting
error. The synthetic locales `en-XA` and `ar-XB` transform literal fragments
while keeping substituted values isolated. The latter requests right-to-left
layout.
