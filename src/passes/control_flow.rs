use std::fmt::Write;

use oxc::allocator::{GetAllocator, TakeIn};
use oxc::ast::ast::{FunctionBody, Statement, VariableDeclarationKind};
use oxc_traverse::{Traverse, TraverseCtx};

use super::{Rng, parse_statements};

const MIN_STATEMENTS: usize = 3;

/// Flattens a function body into a dispatcher driven by a state variable, so the
/// order of its top-level statements is no longer visible in the source.
///
/// Execution order is preserved exactly: statement `i` always runs before
/// statement `i + 1`. Only the top-level layout changes; nested statements are
/// left as they are. A body that cannot be flattened without risking a change in
/// behavior is left untouched.
pub struct ControlFlow<'r> {
    rng: &'r mut Rng,
}

impl<'r> ControlFlow<'r> {
    pub fn new(rng: &'r mut Rng) -> Self {
        ControlFlow { rng }
    }

    fn flatten<'a>(&mut self, node: &mut FunctionBody<'a>, ctx: &mut TraverseCtx<'a, ()>) {
        let count = node.statements.len();

        if count < MIN_STATEMENTS || !flattenable(&node.statements) {
            return;
        }

        let state = ctx.generate_uid_name("c");
        let state = state.as_str();

        // The state values, so the dispatcher does not simply count up.
        let mut labels: Vec<usize> = (0..count).collect();
        self.rng.shuffle(&mut labels);

        // Case `i` runs statement `i` and advances to the next state; the last
        // advances to `count`, which is no label and so ends the loop.
        let mut source = String::new();
        write!(
            source,
            "var {state}={};while({state}!=={count}){{switch({state}){{",
            labels[0]
        )
        .unwrap();

        for index in 0..count {
            let next = labels.get(index + 1).copied().unwrap_or(count);
            write!(source, "case {}:{state}={next};break;", labels[index]).unwrap();
        }

        source.push_str("}}");

        let statements = node.statements.take_in(&ctx.ast).into_iter().map(as_var);
        let mut dispatcher = parse_statements(ctx.ast.allocator(), &source);

        if let Some(switch) = find_switch(&mut dispatcher) {
            for (case, statement) in switch.cases.iter_mut().zip(statements) {
                case.consequent.insert(0, statement);
            }

            // Shuffle the textual order of the cases now that each holds its
            // statement; the state values already decide execution order.
            self.rng.shuffle(&mut switch.cases);
        }

        node.statements = dispatcher;
    }
}

// The dispatcher re-enters the switch block on every state transition, which
// resets the block's lexical bindings and changes hoisting. Only flatten a body
// whose top-level declarations keep their meaning once moved into a case:
// function and class declarations are callable before their textual position,
// and `using` ties disposal to block exit. `let` and `const` are reset on
// re-entry, so `as_var` converts them to function-scoped `var`.
fn flattenable(statements: &[Statement]) -> bool {
    statements.iter().all(|statement| match statement {
        Statement::FunctionDeclaration(_) | Statement::ClassDeclaration(_) => false,
        Statement::VariableDeclaration(declaration) => !matches!(
            declaration.kind,
            VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing
        ),
        _ => true,
    })
}

fn as_var(mut statement: Statement) -> Statement {
    if let Statement::VariableDeclaration(declaration) = &mut statement {
        if declaration.kind.is_lexical() {
            declaration.kind = VariableDeclarationKind::Var;
        }
    }

    statement
}

fn find_switch<'a, 'b>(
    dispatcher: &'b mut [Statement<'a>],
) -> Option<&'b mut oxc::ast::ast::SwitchStatement<'a>> {
    let Some(Statement::WhileStatement(while_statement)) = dispatcher.get_mut(1) else {
        return None;
    };

    let Statement::BlockStatement(block) = &mut while_statement.body else {
        return None;
    };

    match block.body.first_mut() {
        Some(Statement::SwitchStatement(switch)) => Some(switch),
        _ => None,
    }
}

impl<'a> Traverse<'a, ()> for ControlFlow<'_> {
    // Flatten on exit, after the original children have been walked, so the
    // traversal never descends into the dispatcher nodes this injects.
    fn exit_function_body(&mut self, node: &mut FunctionBody<'a>, ctx: &mut TraverseCtx<'a, ()>) {
        self.flatten(node, ctx);
    }
}
