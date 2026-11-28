use std::collections::HashMap;

use oxc::allocator::{GetAllocator, Vec as ArenaVec};
use oxc::ast::ast::{Argument, Expression, Program};
use oxc::span::SPAN;
use oxc::syntax::number::NumberBase;
use oxc::syntax::symbol::SymbolFlags;
use oxc_traverse::{BoundIdentifier, Traverse, TraverseCtx};

use super::{Rng, parse_statements};

/// Moves every string literal into a per-module array and replaces each with a
/// call into a decoder, so the strings no longer appear verbatim in the source.
/// The array stores each string reversed, and is rotated by a seed-dependent
/// amount; the decoder undoes both.
pub struct Strings<'a, 'r> {
    rng: &'r mut Rng,
    names: Option<Names<'a>>,
    indices: HashMap<String, usize>,
    order: Vec<String>,
}

struct Names<'a> {
    array: BoundIdentifier<'a>,
    decode: BoundIdentifier<'a>,
}

impl<'a, 'r> Strings<'a, 'r> {
    pub fn new(rng: &'r mut Rng) -> Self {
        Strings {
            rng,
            names: None,
            indices: HashMap::new(),
            order: Vec::new(),
        }
    }

    fn intern(&mut self, value: &str) -> usize {
        if let Some(&index) = self.indices.get(value) {
            return index;
        }

        let index = self.order.len();
        self.order.push(value.to_string());
        self.indices.insert(value.to_string(), index);
        index
    }

    fn prelude(&mut self, array: &str, decode: &str) -> String {
        let length = self.order.len();
        let rotation = self.rng.below(length);

        let mut elements = String::new();

        for position in 0..length {
            if position != 0 {
                elements.push(',');
            }

            let index = (position + length - rotation) % length;
            let reversed: String = self.order[index].chars().rev().collect();
            elements.push_str(&serde_json::to_string(&reversed).expect("string is serializable"));
        }

        format!(
            "var {array}=[{elements}];\
             function {decode}(i){{return [...{array}[(i+{rotation})%{length}]].reverse().join('')}}"
        )
    }
}

impl<'a> Traverse<'a, ()> for Strings<'a, '_> {
    fn enter_program(&mut self, _node: &mut Program<'a>, ctx: &mut TraverseCtx<'a, ()>) {
        let array = ctx.generate_uid_in_root_scope("s", SymbolFlags::FunctionScopedVariable);
        let decode = ctx.generate_uid_in_root_scope("d", SymbolFlags::FunctionScopedVariable);

        self.names = Some(Names { array, decode });
    }

    fn enter_expression(&mut self, node: &mut Expression<'a>, ctx: &mut TraverseCtx<'a, ()>) {
        let Expression::StringLiteral(literal) = node else {
            return;
        };

        // A string literal in a non-computed key position (`{ "a": 1 }`, class
        // members, destructuring, import attributes) is part of the grammar, not
        // an expression that can be replaced with a decoder call.
        if ctx.parent().is_parent_of_property_key()
            || ctx.parent().is_parent_of_import_attribute_key()
        {
            return;
        }

        let Some(value) = literal.value.as_str() else {
            return;
        };

        let index = self.intern(value);

        let Some(names) = &self.names else { return };

        let callee = Expression::new_identifier(SPAN, names.decode.name, &ctx.ast);

        let argument = Expression::new_numeric_literal(
            SPAN,
            index as f64,
            None,
            NumberBase::Decimal,
            &ctx.ast,
        );

        let mut arguments = ArenaVec::new_in(&ctx.ast);
        arguments.push(Argument::from(argument));

        *node = Expression::new_call_expression(SPAN, callee, None, arguments, false, &ctx.ast);
    }

    // Emit the array and decoder on exit, once every literal has been interned.
    fn exit_program(&mut self, node: &mut Program<'a>, ctx: &mut TraverseCtx<'a, ()>) {
        let (array, decode) = match &self.names {
            Some(names) => (names.array.name, names.decode.name),
            None => return,
        };

        if self.order.is_empty() {
            return;
        }

        let source = self.prelude(array.as_str(), decode.as_str());
        let prelude = parse_statements(ctx.ast.allocator(), &source);

        node.body.splice(0..0, prelude);
    }
}
