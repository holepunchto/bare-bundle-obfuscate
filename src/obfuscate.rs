use oxc::allocator::Allocator;
use oxc::codegen::{Codegen, CodegenOptions, CommentOptions};
use oxc::diagnostics::OxcDiagnostic;
use oxc::mangler::{MangleOptions, Mangler};
use oxc::parser::{ParseOptions, Parser};
use oxc::semantic::SemanticBuilder;
use oxc::span::SourceType;
use oxc_traverse::traverse_mut;

use std::collections::HashSet;

use crate::bundle::{Bundle, Data};
use crate::passes::{self, Rng};

pub const STRINGS: u32 = 1 << 0;
pub const PROPERTIES: u32 = 1 << 1;
pub const RENAME: u32 = 1 << 2;
pub const CONTROL_FLOW: u32 = 1 << 3;
pub const DEAD_CODE: u32 = 1 << 4;
pub const WHITESPACE: u32 = 1 << 5;
pub const COMMENTS: u32 = 1 << 6;

pub struct Options {
    pub flags: u32,
    pub seed: u32,
}

pub struct Diagnostic {
    pub url: String,
    pub start: u32,
    pub end: u32,
    pub message: String,
}

impl Diagnostic {
    fn new(url: &str, message: impl Into<String>) -> Self {
        Diagnostic {
            url: url.into(),
            start: 0,
            end: 0,
            message: message.into(),
        }
    }

    fn from_oxc(url: &str, diagnostic: &OxcDiagnostic) -> Self {
        let span = diagnostic.labels.first().map(|label| label.span());

        Diagnostic {
            url: url.into(),
            start: span.map_or(0, |span| span.start),
            end: span.map_or(0, |span| span.end),
            message: diagnostic.message.to_string(),
        }
    }
}

pub fn obfuscate(input: &[u8], options: &Options) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let mut bundle = Bundle::parse(input).map_err(|message| vec![Diagnostic::new("", message)])?;

    let assets: HashSet<String> = bundle.assets().map(String::from).collect();

    let mut allocator = Allocator::default();
    let mut diagnostics = Vec::new();

    for file in &mut bundle.files {
        if assets.contains(file.url.as_str()) {
            continue;
        }

        let source_type = match handling(file.kind.as_deref(), &file.url) {
            Handling::JavaScript(source_type) => source_type,
            Handling::Json => {
                if options.flags & WHITESPACE != 0 {
                    file.data = Data::Owned(strip_json_whitespace(file.data.as_bytes()));
                }

                continue;
            }
            Handling::Verbatim => continue,
        };

        let Ok(source) = std::str::from_utf8(file.data.as_bytes()) else {
            diagnostics.push(Diagnostic::new(&file.url, "Module is not valid UTF-8"));
            continue;
        };

        allocator.reset();

        match obfuscate_module(&allocator, source, source_type, options, &file.url) {
            Ok(code) => file.data = Data::Owned(code.into_bytes()),
            Err(errors) => diagnostics.extend(
                errors
                    .iter()
                    .map(|error| Diagnostic::from_oxc(&file.url, error)),
            ),
        }
    }

    if diagnostics.is_empty() {
        Ok(bundle.serialize())
    } else {
        Err(diagnostics)
    }
}

// The module is handled as it would be in a bundle, so one that a bundle would
// leave untouched is returned as it is. The URL seeds the module the way the
// key of a module of a bundle does.
pub fn obfuscate_one(
    url: &str,
    kind: Option<&str>,
    input: &[u8],
    options: &Options,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let source_type = match handling(kind, url) {
        Handling::JavaScript(source_type) => source_type,
        Handling::Json if options.flags & WHITESPACE != 0 => {
            return Ok(strip_json_whitespace(input));
        }
        Handling::Json | Handling::Verbatim => return Ok(input.to_vec()),
    };

    let Ok(source) = std::str::from_utf8(input) else {
        return Err(vec![Diagnostic::new(url, "Module is not valid UTF-8")]);
    };

    let allocator = Allocator::default();

    obfuscate_module(&allocator, source, source_type, options, url)
        .map(String::into_bytes)
        .map_err(|errors| {
            errors
                .iter()
                .map(|error| Diagnostic::from_oxc(url, error))
                .collect()
        })
}

enum Handling {
    JavaScript(SourceType),
    Json,
    Verbatim,
}

fn handling(kind: Option<&str>, url: &str) -> Handling {
    match kind {
        Some("script") => Handling::JavaScript(SourceType::cjs()),
        Some("module") => Handling::JavaScript(SourceType::mjs()),
        Some("json") => Handling::Json,
        Some(_) => Handling::Verbatim,
        None => handling_for_extension(url),
    }
}

// Without a recorded type, a '.js' file may be either CommonJS or an ES module,
// so let the parser decide from the presence of module syntax.
fn handling_for_extension(url: &str) -> Handling {
    if url.ends_with(".cjs") {
        Handling::JavaScript(SourceType::cjs())
    } else if url.ends_with(".mjs") {
        Handling::JavaScript(SourceType::mjs())
    } else if url.ends_with(".js") {
        Handling::JavaScript(SourceType::unambiguous())
    } else if url.ends_with(".json") {
        Handling::Json
    } else {
        Handling::Verbatim
    }
}

fn obfuscate_module(
    allocator: &Allocator,
    source: &str,
    source_type: SourceType,
    options: &Options,
    url: &str,
) -> Result<String, Vec<OxcDiagnostic>> {
    let flags = options.flags;

    let parse_options = ParseOptions {
        allow_return_outside_function: true,
        ..ParseOptions::default()
    };

    let parsed = Parser::new(allocator, source, source_type)
        .with_options(parse_options)
        .parse();

    if parsed.diagnostics.has_errors() {
        return Err(parsed.diagnostics.into_iter().collect());
    }

    let mut program = parsed.program;

    // Bare evaluates every module that is not an ES module inside a function
    // wrapper, so its top-level bindings are local and safe to rename.
    if !program.source_type.is_module() {
        program.source_type = SourceType::cjs();
    }

    let semantic = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .build(&program);

    if semantic.diagnostics.has_errors() {
        return Err(semantic.diagnostics.into_iter().collect());
    }

    // A per-module stream so that one module's layout does not leak the seed to
    // another, while a given seed and source always obfuscate the same way.
    let mut rng = Rng::seeded(options.seed, url);

    // Traverse-based passes need scope information. The structural passes inject
    // new scopes, so scoping is rebuilt after each of them; the others leave it
    // consistent and thread it through.
    let mut scoping = semantic.semantic.into_scoping();

    if flags & DEAD_CODE != 0 {
        let mut pass = passes::DeadCode::new(&mut rng);
        traverse_mut(&mut pass, allocator, &mut program, scoping, ());
        scoping = SemanticBuilder::new()
            .build(&program)
            .semantic
            .into_scoping();
    }

    if flags & CONTROL_FLOW != 0 {
        let mut pass = passes::ControlFlow::new(&mut rng);
        traverse_mut(&mut pass, allocator, &mut program, scoping, ());
        scoping = SemanticBuilder::new()
            .build(&program)
            .semantic
            .into_scoping();
    }

    if flags & PROPERTIES != 0 {
        let mut pass = passes::Properties::new();
        scoping = traverse_mut(&mut pass, allocator, &mut program, scoping, ());
    }

    if flags & STRINGS != 0 {
        let mut pass = passes::Strings::new(&mut rng);
        scoping = traverse_mut(&mut pass, allocator, &mut program, scoping, ());
    }

    let _ = scoping;

    let scoping = if flags & RENAME != 0 {
        let options = MangleOptions {
            top_level: Some(true),
            ..MangleOptions::default()
        };

        Some(Mangler::new().with_options(options).build(&program).scoping)
    } else {
        None
    };

    let codegen_options = CodegenOptions {
        minify: flags & WHITESPACE != 0,
        comments: if flags & COMMENTS != 0 {
            CommentOptions::disabled()
        } else {
            CommentOptions::default()
        },
        ..CodegenOptions::default()
    };

    Ok(Codegen::new()
        .with_options(codegen_options)
        .with_scoping(scoping)
        .build(&program)
        .code)
}

fn strip_json_whitespace(input: &[u8]) -> Vec<u8> {
    let mut output = Vec::with_capacity(input.len());
    let mut in_string = false;
    let mut escaped = false;

    for &c in input {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == b'"' {
                in_string = false;
            }
        } else if c == b'"' {
            in_string = true;
        } else if matches!(c, b' ' | b'\t' | b'\n' | b'\r') {
            continue;
        }

        output.push(c);
    }

    output
}
