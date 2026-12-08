//! Tildes for subscript `~text~`, delete `~~text~~` and strike `~~~text~~~`.
//!
//! CommonMark has none of the three. GFM strikethrough claims the tilde and
//! accepts `~x~` and `~~x~~` alike, so by default this extension takes only the
//! single tilde, for subscript, and leaves the doubled one to strikethrough.
//! [`TildeOptions`] turns on `delete` (`~~x~~` as `<del>`) and `strike`
//! (`~~~x~~~` as `<s>`) for a parser that does not register GFM strikethrough.
//!
//! The delimiter rules are rushdown's: a tilde run may not open or close against
//! a space, which keeps `~ not sub~` literal text, and only runs of the same
//! length pair. With `no_space` (on by default) subscript content may not hold
//! an unescaped space either; `\ ` is a space.
//!
//! The parser half ([`tilde_parser_extension`]) builds the nodes and the
//! renderer half ([`tilde_html_renderer_extension`]) writes `<sub>`, `<del>` and
//! `<s>`. A caller that reads the nodes into a model of its own needs only the
//! first.

use std::{
    any::TypeId,
    fmt::{self, Write},
    marker::PhantomData,
};

use rushdown::{
    ast::{
        pp_indent, Arena, InlineChars, KindData, NodeKind, NodeRef, NodeType, PrettyPrint, Text,
        WalkStatus,
    },
    parser::{
        self, parse_delimiter, parser_extension, AnyAstTransformer, AnyInlineParser,
        AstTransformer, Delimiter, DelimiterProcessor, InlineParser, ParserExtension,
        PRIORITY_EMPHASIS,
    },
    renderer::{
        html::{renderer_extension, RendererExtension},
        BoxRenderNode, Context, NoRendererOptions, NodeRenderer, NodeRendererRegistry, RenderNode,
        TextWrite,
    },
    text::{self, Reader},
    Result,
};

/// Defines a payload-free inline node and the renderer that wraps it in `$tag`.
macro_rules! tilde_node {
    ($(#[$doc:meta])* $node:ident, $renderer:ident, $tag:literal) => {
        $(#[$doc])*
        #[derive(Debug, Default)]
        pub struct $node {}

        impl $node {
            #[doc = concat!("Creates a new [`", stringify!($node), "`] node.")]
            pub fn new() -> Self {
                Self {}
            }
        }

        impl NodeKind for $node {
            fn typ(&self) -> NodeType {
                NodeType::Inline
            }

            fn kind_name(&self) -> &'static str {
                stringify!($node)
            }
        }

        impl PrettyPrint for $node {
            fn pretty_print(&self, w: &mut dyn Write, _source: &str, level: usize) -> fmt::Result {
                writeln!(w, "{}{}", pp_indent(level), self.kind_name())
            }
        }

        impl InlineChars for $node {}

        impl From<$node> for KindData {
            fn from(node: $node) -> Self {
                KindData::Extension(Box::new(node))
            }
        }

        #[doc = concat!("Writes `<", $tag, ">` around a [`", stringify!($node), "`] node.")]
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $renderer<W> {
            _writer: PhantomData<W>,
        }

        impl<W> $renderer<W> {
            /// Creates a renderer for the given output writer type.
            pub fn new() -> Self {
                Self {
                    _writer: PhantomData,
                }
            }
        }

        impl<W: TextWrite> RenderNode<W> for $renderer<W> {
            fn render_node<'a>(
                &self,
                w: &mut W,
                _source: &'a str,
                _arena: &'a Arena,
                _node_ref: NodeRef,
                entering: bool,
                _context: &mut Context,
            ) -> Result<WalkStatus> {
                w.write_str(if entering {
                    concat!("<", $tag, ">")
                } else {
                    concat!("</", $tag, ">")
                })?;
                Ok(WalkStatus::Continue)
            }
        }

        impl<'cb, W> NodeRenderer<'cb, W> for $renderer<W>
        where
            W: TextWrite + 'cb,
        {
            fn register_node_renderer_fn(self, nrr: &mut impl NodeRendererRegistry<'cb, W>) {
                nrr.register_node_renderer_fn(TypeId::of::<$node>(), BoxRenderNode::new(self));
            }
        }
    };
}

tilde_node!(
    /// A subscript run: `~text~`, rendered as `<sub>`.
    Subscript,
    SubscriptHtmlRenderer,
    "sub"
);
tilde_node!(
    /// A delete run: `~~text~~`, rendered as `<del>`.
    Delete,
    DeleteHtmlRenderer,
    "del"
);
tilde_node!(
    /// A strike run: `~~~text~~~`, rendered as `<s>`.
    Strike,
    StrikeHtmlRenderer,
    "s"
);

/// Which tilde spellings are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TildeOptions {
    /// `~text~` becomes [`Subscript`]. Default on.
    pub subscript: bool,
    /// `~~text~~` becomes [`Delete`]. Default off, so GFM strikethrough keeps it.
    pub delete: bool,
    /// `~~~text~~~` becomes [`Strike`]. Default off.
    pub strike: bool,
    /// Subscript content may not hold an unescaped space; `\ ` is a space.
    /// Default on.
    pub no_space: bool,
}

impl Default for TildeOptions {
    fn default() -> Self {
        Self {
            subscript: true,
            delete: false,
            strike: false,
            no_space: true,
        }
    }
}

impl parser::ParserOptions for TildeOptions {}

fn is_delimiter(c: u8) -> bool {
    c == b'~'
}

/// Only runs of the same length pair, so `~~x~` never mixes delete and subscript.
fn can_open_closer(opener: &Delimiter, closer: &Delimiter) -> bool {
    opener.char() == closer.char() && opener.length() == closer.length()
}

/// rushdown consumes at most two delimiters per match, so a run of three pairs
/// as a delete inside a subscript; [`TildeTransformer`] turns that into a strike.
fn on_match(arena: &mut Arena, consumes: usize) -> NodeRef {
    if consumes == 2 {
        arena.new_node(Delete::new())
    } else {
        arena.new_node(Subscript::new())
    }
}

/// [`InlineParser`] for tilde runs of one, two and three.
#[derive(Debug)]
pub struct TildeParser {
    processor: DelimiterProcessor,
    options: TildeOptions,
}

impl Default for TildeParser {
    fn default() -> Self {
        Self::with_options(TildeOptions::default())
    }
}

impl TildeParser {
    /// Returns a parser with the default options.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a parser reading only the spellings `options` enables.
    pub fn with_options(options: TildeOptions) -> Self {
        Self {
            processor: DelimiterProcessor::new(is_delimiter, can_open_closer, on_match),
            options,
        }
    }
}

impl InlineParser for TildeParser {
    fn trigger(&self) -> &[u8] {
        b"~"
    }

    fn parse(
        &self,
        arena: &mut Arena,
        parent_ref: NodeRef,
        reader: &mut text::BlockReader,
        ctx: &mut parser::Context,
    ) -> Option<NodeRef> {
        // Count the run before pushing a delimiter: a run this parser does not
        // own must leave nothing behind, or it would mispair GFM strikethrough's
        // own run, tried next at the same position. The precending check covers
        // the scanner retrying inside a longer run.
        let (line, _) = reader.peek_line_bytes()?;
        let run = line.iter().take_while(|&&c| c == b'~').count();
        let enabled = match run {
            1 => self.options.subscript,
            2 => self.options.delete,
            3 => self.options.strike,
            _ => false,
        };
        if !enabled || reader.precending_charater() == '~' {
            return None;
        }
        parse_delimiter(arena, parent_ref, reader, 1, &self.processor, ctx)
    }
}

impl From<TildeParser> for AnyInlineParser {
    fn from(parser: TildeParser) -> Self {
        AnyInlineParser::Extension(Box::new(parser))
    }
}

/// Where this parser sits relative to GFM strikethrough, which is registered at
/// [`PRIORITY_EMPHASIS`]; a lower number is tried first.
const PRIORITY_TILDE: u32 = PRIORITY_EMPHASIS - 100;

/// Returns a parser extension that reads the tilde spellings `options` enables.
///
/// This half only builds the nodes. A caller rendering through rushdown's HTML
/// renderer also wants [`tilde_html_renderer_extension`].
pub fn tilde_parser_extension(options: TildeOptions) -> impl ParserExtension {
    parser_extension(move |p| {
        p.add_inline_parser(TildeParser::with_options, options, PRIORITY_TILDE);
        p.add_ast_transformer(TildeTransformer::with_options, options, 0);
    })
}

/// Finishes what delimiter matching cannot express, after inline parsing:
/// a run of three becomes a [`Strike`], and with `no_space` a subscript holding
/// an unescaped space is turned back into its tildes and text while each `\ `
/// in a kept one loses its backslash. Every text node it creates indexes the
/// source, so positions stay exact.
#[derive(Debug)]
pub struct TildeTransformer {
    options: TildeOptions,
}

impl TildeTransformer {
    /// Returns a transformer for the given options.
    pub fn with_options(options: TildeOptions) -> Self {
        Self { options }
    }
}

impl From<TildeTransformer> for AnyAstTransformer {
    fn from(transformer: TildeTransformer) -> Self {
        AnyAstTransformer::Extension(Box::new(transformer))
    }
}

impl AstTransformer for TildeTransformer {
    fn transform(
        &self,
        arena: &mut Arena,
        doc_ref: NodeRef,
        reader: &mut text::BasicReader,
        _context: &mut parser::Context,
    ) {
        let source = reader.source().as_bytes();
        let mut subscripts = vec![];
        collect(arena, doc_ref, &mut |arena, node| {
            if is::<Subscript>(arena, node) {
                subscripts.push(node);
            }
        });
        // Innermost last in document order; work from the end so a parent's walk
        // never meets a node already detached.
        for node in subscripts.into_iter().rev() {
            if self.options.strike && strike_pair(arena, node, source).is_some() {
                to_strike(arena, node);
                continue;
            }
            if !self.options.no_space {
                continue;
            }
            let mut texts = vec![];
            collect(arena, node, &mut |arena, child| {
                if let KindData::Text(text) = arena[child].kind_data() {
                    if let Some(index) = text.index() {
                        texts.push((child, index.start(), index.stop()));
                    }
                }
            });
            let spaced = texts.iter().any(|&(_, start, stop)| {
                (start..stop).any(|at| {
                    source[at].is_ascii_whitespace() && (at == 0 || source[at - 1] != b'\\')
                })
            });
            if spaced {
                unwrap(arena, node, source, &texts);
            } else {
                for (text, start, stop) in texts {
                    drop_space_escapes(arena, text, source, start, stop);
                }
            }
        }
    }
}

fn is<T: 'static>(arena: &Arena, node: NodeRef) -> bool {
    matches!(arena[node].kind_data(), KindData::Extension(data) if data.as_any().is::<T>())
}

/// The inner [`Delete`] when `node` is a subscript wrapping exactly one delete
/// and opened by a run of exactly three tildes.
fn strike_pair(arena: &Arena, node: NodeRef, source: &[u8]) -> Option<NodeRef> {
    let child = arena[node].first_child()?;
    if arena[child].next_sibling().is_some() || !is::<Delete>(arena, child) {
        return None;
    }
    let open = arena[node].pos()?;
    let run = source[open..].iter().take_while(|&&c| c == b'~').count();
    (run == 3).then_some(child)
}

/// Replaces a subscript-around-delete with one [`Strike`] holding the content.
fn to_strike(arena: &mut Arena, node: NodeRef) {
    let (Some(parent), Some(delete)) = (arena[node].parent(), arena[node].first_child()) else {
        return;
    };
    let strike = arena.new_node(Strike::new());
    if let Some(pos) = arena[node].pos() {
        arena[strike].set_pos(pos);
    }
    while let Some(child) = arena[delete].first_child() {
        child.remove(arena);
        strike.append_child(arena, child);
    }
    parent.replace_child(arena, node, strike);
}

/// Visits `node` and every descendant in document order.
fn collect(arena: &Arena, node: NodeRef, visit: &mut impl FnMut(&Arena, NodeRef)) {
    visit(arena, node);
    let mut child = arena[node].first_child();
    while let Some(current) = child {
        collect(arena, current, visit);
        child = arena[current].next_sibling();
    }
}

/// Replaces a subscript with its opening tilde, its children and its closing
/// tilde, all as source-indexed text.
fn unwrap(arena: &mut Arena, node: NodeRef, source: &[u8], texts: &[(NodeRef, usize, usize)]) {
    let (Some(parent), Some(open)) = (arena[node].parent(), arena[node].pos()) else {
        return;
    };
    // The closing tilde is the first one after the content's last text byte.
    let after = texts
        .iter()
        .map(|&(_, _, stop)| stop)
        .max()
        .unwrap_or(open + 1);
    let close = source[after..]
        .iter()
        .position(|&c| c == b'~')
        .map(|offset| after + offset);
    let opener = arena.new_node(Text::new((open, open + 1)));
    parent.insert_before(arena, node, opener);
    while let Some(child) = arena[node].first_child() {
        child.remove(arena);
        parent.insert_before(arena, node, child);
    }
    if let Some(close) = close {
        let closer = arena.new_node(Text::new((close, close + 1)));
        parent.insert_before(arena, node, closer);
    }
    node.remove(arena);
}

/// Splits a text node around each `\ `, dropping the backslash byte.
fn drop_space_escapes(arena: &mut Arena, text: NodeRef, source: &[u8], start: usize, stop: usize) {
    let escapes: Vec<usize> = (start..stop.saturating_sub(1))
        .filter(|&at| source[at] == b'\\' && source[at + 1] == b' ')
        .collect();
    let Some(parent) = arena[text].parent() else {
        return;
    };
    if escapes.is_empty() {
        return;
    }
    let mut from = start;
    for at in escapes {
        if at > from {
            let piece = arena.new_node(Text::new((from, at)));
            parent.insert_before(arena, text, piece);
        }
        from = at + 1;
    }
    let piece = arena.new_node(Text::new((from, stop)));
    parent.insert_before(arena, text, piece);
    text.remove(arena);
}

/// Returns a renderer extension writing [`Subscript`] as `<sub>`, [`Delete`] as
/// `<del>` and [`Strike`] as `<s>`.
///
/// Pair it with [`tilde_parser_extension`] in `new_markdown_to_html`. A caller
/// with its own renderer needs none of it.
pub fn tilde_html_renderer_extension<'cb, W>() -> impl RendererExtension<'cb, W>
where
    W: TextWrite + 'cb,
{
    renderer_extension(move |r| {
        r.add_node_renderer(SubscriptHtmlRenderer::new, NoRendererOptions);
        r.add_node_renderer(DeleteHtmlRenderer::new, NoRendererOptions);
        r.add_node_renderer(StrikeHtmlRenderer::new, NoRendererOptions);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rushdown::{
        new_markdown_to_html,
        parser::{gfm_strikethrough, Options},
        renderer::html::{self, NO_EXTENSIONS},
    };

    /// Parses `source` with the default options and GFM strikethrough:
    /// subscript takes the lone tilde and leaves the doubled one to
    /// strikethrough.
    fn render(source: &str) -> String {
        let to_html = new_markdown_to_html::<String>(
            Options::default(),
            html::Options::default(),
            gfm_strikethrough().and(tilde_parser_extension(TildeOptions::default())),
            tilde_html_renderer_extension(),
        );
        let mut out = String::new();
        to_html(&mut out, source).expect("rendering a tilde page must not fail");
        out
    }

    /// The common case: a chemical formula, with the text around it untouched.
    #[test]
    fn tilde_renders_subscript() {
        let html = render("Water is H~2~O.\n");
        assert!(html.contains("H<sub>2</sub>O"), "got:\n{html}");
        assert!(html.contains("Water is"), "got:\n{html}");
    }

    /// The trade the crate makes, pinned: a doubled tilde is still strikethrough
    /// and is never read as subscript.
    #[test]
    fn a_doubled_tilde_is_still_strikethrough() {
        let html = render("This is ~~gone~~ now.\n");
        assert!(html.contains("<del>gone</del>"), "got:\n{html}");
        assert!(!html.contains("<sub>"), "got:\n{html}");
    }

    /// Both spellings on one line, because they share a delimiter and the whole
    /// design rests on the parser seeing them in the right order.
    #[test]
    fn subscript_and_strikethrough_coexist() {
        let html = render("H~2~O and ~~gone~~.\n");
        assert!(html.contains("H<sub>2</sub>O"), "got:\n{html}");
        assert!(html.contains("<del>gone</del>"), "got:\n{html}");
    }

    /// A tilde touching a space opens nothing, which is rushdown's own rule.
    #[test]
    fn a_tilde_against_a_space_stays_literal() {
        let html = render("About ~ not sub~ at all.\n");
        assert!(!html.contains("<sub>"), "got:\n{html}");
        assert!(
            html.contains('~'),
            "the tildes must survive as text:\n{html}"
        );
    }

    /// With the default options a run of three stays literal text.
    #[test]
    fn a_run_of_three_tildes_stays_literal() {
        let html = render("This will ~~~not~~~ strike.\n");
        assert!(!html.contains("<sub>"), "got:\n{html}");
        assert!(!html.contains("<del>"), "got:\n{html}");
    }

    /// Subscript content is inline content, so formatting inside it still
    /// applies. The renderer wraps what the walk produces; it does not flatten.
    #[test]
    fn subscript_nests_inline_formatting() {
        let html = render("A ~*bold*~ subscript.\n");
        assert!(html.contains("<sub><em>bold</em></sub>"), "got:\n{html}");
    }

    /// Adding the extension must not change a page that has no tildes.
    #[test]
    fn a_page_without_tildes_is_unchanged() {
        let source = "Just **text**.\n";
        let mut baseline = String::new();
        new_markdown_to_html::<String>(
            Options::default(),
            html::Options::default(),
            gfm_strikethrough(),
            NO_EXTENSIONS,
        )(&mut baseline, source)
        .expect("the baseline render must not fail");
        assert_eq!(baseline, render(source), "tildes changed a tilde-free page");
    }

    /// A tree dump has to name the node. The node carries no payload, so without
    /// this the dump shows an indented blank line with nothing to identify it.
    #[test]
    fn pretty_print_names_the_node_at_its_indent() {
        let mut out = String::new();
        Subscript::new()
            .pretty_print(&mut out, "", 2)
            .expect("pretty_print must not fail");
        assert_eq!(out, "    Subscript\n");
    }

    /// Every spelling on, GFM strikethrough off: the configuration that owns all
    /// three tilde runs.
    fn render_all(source: &str) -> String {
        let options = TildeOptions {
            delete: true,
            strike: true,
            ..TildeOptions::default()
        };
        let to_html = new_markdown_to_html::<String>(
            Options::default(),
            html::Options::default(),
            tilde_parser_extension(options),
            tilde_html_renderer_extension(),
        );
        let mut out = String::new();
        to_html(&mut out, source).expect("rendering a tilde page must not fail");
        out
    }

    /// The defaults leave `~~` and `~~~` alone, so GFM strikethrough still works.
    #[test]
    fn defaults_read_only_subscript() {
        let options = TildeOptions::default();
        assert!(options.subscript && options.no_space);
        assert!(!options.delete && !options.strike);
    }

    /// A doubled tilde is a delete when that spelling is on.
    #[test]
    fn a_doubled_tilde_deletes() {
        let html = render_all("This is ~~gone~~ now.\n");
        assert!(
            html.contains("This is <del>gone</del> now."),
            "got:\n{html}"
        );
    }

    /// A tripled tilde is a strike when that spelling is on.
    #[test]
    fn a_tripled_tilde_strikes() {
        let html = render_all("This is ~~~old~~~ now.\n");
        assert!(html.contains("This is <s>old</s> now."), "got:\n{html}");
        assert!(
            !html.contains("<sub>") && !html.contains("<del>"),
            "got:\n{html}"
        );
    }

    /// All three spellings on one line, each closed by its own run length.
    #[test]
    fn the_three_spellings_coexist() {
        let html = render_all("H~2~O, ~~gone~~ and ~~~old~~~.\n");
        assert!(html.contains("H<sub>2</sub>O"), "got:\n{html}");
        assert!(html.contains("<del>gone</del>"), "got:\n{html}");
        assert!(html.contains("<s>old</s>"), "got:\n{html}");
    }

    /// Runs of different lengths never pair.
    #[test]
    fn runs_of_different_lengths_do_not_pair() {
        let html = render_all("a ~~x~ b\n");
        assert!(
            !html.contains("<sub>") && !html.contains("<del>"),
            "got:\n{html}"
        );
    }

    /// Strike and delete content is inline content, spaces included.
    #[test]
    fn strike_and_delete_allow_spaces_and_nesting() {
        let html = render_all("~~two words~~ and ~~~*old* text~~~\n");
        assert!(html.contains("<del>two words</del>"), "got:\n{html}");
        assert!(html.contains("<s><em>old</em> text</s>"), "got:\n{html}");
    }

    /// A run of four or more stays literal.
    #[test]
    fn a_run_of_four_tildes_stays_literal() {
        let html = render_all("a ~~~~x~~~~ b\n");
        assert!(html.contains("~~~~x~~~~"), "got:\n{html}");
    }

    /// Subscript switched off leaves a single tilde literal.
    #[test]
    fn subscript_off_keeps_a_single_tilde_literal() {
        let options = TildeOptions {
            subscript: false,
            ..TildeOptions::default()
        };
        let to_html = new_markdown_to_html::<String>(
            Options::default(),
            html::Options::default(),
            tilde_parser_extension(options),
            tilde_html_renderer_extension(),
        );
        let mut html = String::new();
        to_html(&mut html, "H~2~O\n").unwrap();
        assert!(html.contains("H~2~O"), "got:\n{html}");
    }

    /// With `no_space` (the default) an unescaped space keeps a subscript literal.
    #[test]
    fn a_space_inside_subscript_keeps_it_literal() {
        let html = render("Not ~a b~ lowered.\n");
        assert!(!html.contains("<sub>"), "got:\n{html}");
        assert!(html.contains("Not ~a b~ lowered."), "got:\n{html}");
    }

    /// An escaped space is allowed and publishes as a plain space.
    #[test]
    fn an_escaped_space_is_allowed_inside_subscript() {
        let html = render("Lowered ~a\\ b~ here.\n");
        assert!(
            html.contains("Lowered <sub>a b</sub> here."),
            "got:\n{html}"
        );
    }

    /// A rejected subscript leaves a later valid one on the same line working.
    #[test]
    fn a_rejected_span_leaves_later_tildes_working() {
        let html = render("x~2~ and y~3~\n");
        assert!(
            html.contains("x<sub>2</sub> and y<sub>3</sub>"),
            "got:\n{html}"
        );
    }
}

/// Compiles the README's examples as doctests, so they cannot drift.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
