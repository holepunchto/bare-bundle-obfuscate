use oxc::allocator::TakeIn;
use oxc::ast::ast::Expression;
use oxc::span::SPAN;
use oxc_traverse::{Traverse, TraverseCtx};

/// Rewrites static property access such as `obj.foo` into computed access
/// `obj["foo"]`, so the property name becomes a string literal that the string
/// array pass can then hide.
pub struct Properties;

impl Properties {
    pub fn new() -> Self {
        Properties
    }
}

impl<'a> Traverse<'a, ()> for Properties {
    fn enter_expression(&mut self, node: &mut Expression<'a>, ctx: &mut TraverseCtx<'a, ()>) {
        let Expression::StaticMemberExpression(member) = node else {
            return;
        };

        let object = member.object.take_in(&ctx.ast);
        let key = member.property.name;
        let optional = member.optional;

        let key = Expression::new_string_literal(SPAN, key, None, &ctx.ast);

        *node = Expression::new_computed_member_expression(SPAN, object, key, optional, &ctx.ast);
    }
}
