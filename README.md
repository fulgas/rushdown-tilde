# rushdown-tilde

[![Test](https://github.com/fulgas/rushdown-tilde/actions/workflows/test.yml/badge.svg)](https://github.com/fulgas/rushdown-tilde/actions/workflows/test.yml)
[![Lint](https://github.com/fulgas/rushdown-tilde/actions/workflows/lint.yml/badge.svg)](https://github.com/fulgas/rushdown-tilde/actions/workflows/lint.yml)
[![Security](https://github.com/fulgas/rushdown-tilde/actions/workflows/security.yml/badge.svg)](https://github.com/fulgas/rushdown-tilde/actions/workflows/security.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Subscript, delete and strike for [rushdown](https://github.com/yuin/rushdown),
the CommonMark parser for Rust, using tilde syntax in the style of
[pymdownx.tilde](https://facelessuser.github.io/pymdown-extensions/extensions/tilde/).

| Markdown | HTML | Default |
| --- | --- | --- |
| `H~2~O` | `H<sub>2</sub>O` | on |
| `~a\ b~` | `<sub>a b</sub>` | on |
| `~a b~` | `~a b~` (literal) | on |
| `~~gone~~` | `<del>gone</del>` | off |
| `~~~old~~~` | `<s>old</s>` | off |

## Installation

```toml
[dependencies]
rushdown = "0.19"
rushdown-tilde = "0.1"
```

The minimum supported Rust version is 1.87, the same as rushdown.

## Usage

With the defaults, only the single tilde is read, so rushdown's GFM
strikethrough keeps `~~text~~`:

```rust
use rushdown::{new_markdown_to_html, parser::{self, ParserExtension}, renderer::html};
use rushdown_tilde::{tilde_html_renderer_extension, tilde_parser_extension, TildeOptions};

let to_html = new_markdown_to_html::<String>(
    parser::Options::default(),
    html::Options::default(),
    parser::gfm_strikethrough().and(tilde_parser_extension(TildeOptions::default())),
    tilde_html_renderer_extension(),
);

let mut out = String::new();
to_html(&mut out, "H~2~O and ~~gone~~\n").unwrap();
assert_eq!(out, "<p>H<sub>2</sub>O and <del>gone</del></p>\n");
```

To read all three spellings, turn on `delete` and `strike` and do not register
GFM strikethrough:

```rust
use rushdown::{new_markdown_to_html, parser, renderer::html};
use rushdown_tilde::{tilde_html_renderer_extension, tilde_parser_extension, TildeOptions};

let options = TildeOptions {
    delete: true,
    strike: true,
    ..TildeOptions::default()
};
let to_html = new_markdown_to_html::<String>(
    parser::Options::default(),
    html::Options::default(),
    tilde_parser_extension(options),
    tilde_html_renderer_extension(),
);

let mut out = String::new();
to_html(&mut out, "H~2~O, ~~gone~~ and ~~~old~~~\n").unwrap();
assert_eq!(out, "<p>H<sub>2</sub>O, <del>gone</del> and <s>old</s></p>\n");
```

If you convert rushdown's tree into a model of your own, register only
`tilde_parser_extension` and match the `Subscript`, `Delete` and `Strike` nodes,
which are `KindData::Extension` values.

## Options

| Option | Default | Effect |
| --- | --- | --- |
| `subscript` | `true` | `~text~` becomes `Subscript` (`<sub>`). |
| `delete` | `false` | `~~text~~` becomes `Delete` (`<del>`). Off so GFM strikethrough keeps it. |
| `strike` | `false` | `~~~text~~~` becomes `Strike` (`<s>`). |
| `no_space` | `true` | Subscript content may not contain an unescaped space; `\ ` is a space and its backslash is dropped. |

## Rules

- Delimiters follow rushdown's emphasis rules: a tilde run cannot open before a
  space or close after one.
- Only runs of the same length pair, so `~~x~` is literal. A run of four or more
  is always literal.
- Delete and strike content may contain spaces; formatting nests inside all
  three: `~~~*x*~~~` is `<s><em>x</em></s>`.
- A spelling that is switched off leaves its run to other parsers, such as GFM
  strikethrough, or as literal text.
- Every text node keeps its index into the source, so source positions stay
  exact, including where a `\ ` escape was removed.

## Differences from pymdownx.tilde

- `delete` is off by default, because rushdown's GFM strikethrough already reads
  `~~text~~`.
- `~~~text~~~` as `<s>` is an addition; pymdownx.tilde has no triple spelling.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the
[Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities as described in
[SECURITY.md](SECURITY.md).

## License

MIT, the same license as rushdown. See [LICENSE](LICENSE).
