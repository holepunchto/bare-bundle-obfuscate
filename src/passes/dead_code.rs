use oxc::allocator::{GetAllocator, Vec as ArenaVec};
use oxc::ast::ast::{FunctionBody, Program, Statement};
use oxc_traverse::{Traverse, TraverseCtx};

use super::{Rng, parse_statements};

/// Inserts branches guarded by comparisons that are always false, so the reader
/// has to tell real code from code that never runs.
pub struct DeadCode<'r> {
    rng: &'r mut Rng,
}

impl<'r> DeadCode<'r> {
    pub fn new(rng: &'r mut Rng) -> Self {
        DeadCode { rng }
    }

    fn inject<'a>(
        &mut self,
        body: &mut ArenaVec<'a, Statement<'a>>,
        ctx: &mut TraverseCtx<'a, ()>,
    ) {
        if body.is_empty() {
            return;
        }

        for _ in 0..1 + self.rng.below(2) {
            let position = self.rng.below(body.len() + 1);
            let dead = self.dead_statement(ctx);
            body.insert(position, dead);
        }
    }

    fn dead_statement<'a>(&mut self, ctx: &mut TraverseCtx<'a, ()>) -> Statement<'a> {
        let name = ctx.generate_uid_name("k");

        let low = self.rng.below(1000);
        let high = low + 1 + self.rng.below(1000);
        let value = self.rng.below(1000);
        let factor = self.rng.below(1000);

        let source = format!(
            "if({high}<{low}){{var {name}={value};{name}={name}*{factor}}}",
            name = name.as_str()
        );

        parse_statements(ctx.ast.allocator(), &source)
            .into_iter()
            .next()
            .expect("dead code template has one statement")
    }
}

impl<'a> Traverse<'a, ()> for DeadCode<'_> {
    // Inject on exit, after the original children have been walked, so the
    // traversal never descends into the dead branches this injects.
    fn exit_program(&mut self, node: &mut Program<'a>, ctx: &mut TraverseCtx<'a, ()>) {
        if node.source_type.is_module() {
            return;
        }

        self.inject(&mut node.body, ctx);
    }

    fn exit_function_body(&mut self, node: &mut FunctionBody<'a>, ctx: &mut TraverseCtx<'a, ()>) {
        self.inject(&mut node.statements, ctx);
    }
}
