mod rng;

mod control_flow;
mod dead_code;
mod properties;
mod strings;

pub use control_flow::ControlFlow;
pub use dead_code::DeadCode;
pub use properties::Properties;
pub use rng::Rng;
pub use strings::Strings;

use oxc::allocator::{Allocator, Vec as ArenaVec};
use oxc::ast::ast::Statement;
use oxc::parser::Parser;
use oxc::span::SourceType;

/// Parse a snippet of generated CommonJS source into its statements, allocated
/// in the arena so they can be spliced into a module being obfuscated.
fn parse_statements<'a>(allocator: &'a Allocator, source: &str) -> ArenaVec<'a, Statement<'a>> {
    let source = allocator.alloc_str(source);

    Parser::new(allocator, source, SourceType::cjs())
        .parse()
        .program
        .body
}
