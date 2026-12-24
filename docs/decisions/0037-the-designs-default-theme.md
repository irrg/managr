# 0037. Managr's theme is the design's; themes can ship built in

2026-12-23. Accepted. Amends 0036. Linear MAN-29.

## Decision

`app/theme/managr.json` is the design package's `managr.json`
(`docs/design/2026-12-23/`), as written: warm greys renumbered, a deeper
blue accent, 17 more roles (`field`, `disabled`, `focus`, `control`,
`controlHover`, `accentHover`, `danger`, `warning`, `chartA`, `chartB`, six
`icon…` fills and `onIcon`) and the component tokens of `components.md` §1.
A test checks that the loader's roles and tokens are exactly the design
file's, and that the shipped files equal the design's.

So 0036's promise that the default draws what Managr drew before ends
here, on purpose. What stays: every field `theme()` ever gave is still
there, in the same format, and `column` stays with `surface`'s value.
`raised` is now solid (the box that holds rows) and `hover` a wash.
herdr's `hover` and `selected` now follow Managr's roles of those names
(0036 kept them as washes of their own because Managr's weren't washes).

Themes can also ship in the app (`BUILT_IN` in theme.rs): `loud`, a test
theme, picked like one of yours (`"managr": { "theme": "loud" }`). A file
of yours by the same name takes its place, as your mods do built-ins'.
`managr` stays the only name a file can't take.

## Why

The design session settled what each role is for; keeping the old values
would have meant a second, undesigned look. A loud theme that ships is the
quickest way to see what doesn't read a token yet, without writing a file.

## Costs

- Every built-in mod changes colour at once. Their sizes still come from
  their own numbers until MAN-26.
- herdr's mods embedded in Managr (Asks) get a solid `raised`: an
  option's number chip on a primary option, both `raised`, no longer
  shows as a separate box.
