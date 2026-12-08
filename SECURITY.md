# Security Policy

## Reporting a vulnerability

**Please do not open a public GitHub issue for a security vulnerability.**

Report it privately through GitHub Security Advisories:

1. Go to the [Security tab](../../security/advisories).
2. Click "Report a vulnerability".
3. Describe the issue, how to reproduce it and its impact.

You can expect an initial response within 48 hours and a status update within
five business days. A fix is released as a patch version, and the advisory is
published afterwards, with credit if you want it.

## Supported versions

| Version | Supported |
| --- | --- |
| latest release | :white_check_mark: |
| `main` | :white_check_mark: |
| older releases | :x: |

## Scope

rushdown-tilde parses Markdown text and, through its optional renderer, writes
only the fixed tags `<sub>`, `<del>` and `<s>` and their closing tags. It writes no
attributes, and the text inside those tags is rendered and escaped by rushdown,
not by this crate.

Relevant reports include:

- input that makes the parser panic, loop or use unbounded memory;
- input that makes the renderer emit markup other than those four tags;
- a node whose source positions point outside the input.

Sanitising raw HTML the author wrote is the job of rushdown's own options and of
the application rendering the page, not of this crate.

## Dependencies

CI runs `cargo audit` weekly and on every change, and `cargo deny` checks
advisories, licences and sources.
