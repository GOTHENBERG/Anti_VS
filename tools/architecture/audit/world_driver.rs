//! rustc 1.99.0 workspace wrapper. Only this executable uses rustc_private.
//! Inspect the typed, expanded HIR before codegen, including nested bodies.
#![feature(rustc_private)]
#![forbid(unsafe_code)]
extern crate rustc_driver;
extern crate rustc_hir as hir;
extern crate rustc_interface;
extern crate rustc_middle;
extern crate rustc_span;

use hir::{
    Expr, ExprKind as E, Node, PatKind, UnOp,
    intravisit::{self, Visitor},
};
use rustc_driver::{Callbacks, Compilation};
use rustc_interface::interface;
use rustc_middle::ty::{
    self, Ty, TyCtxt, TypeckResults,
    adjustment::{Adjust, AutoBorrow, AutoBorrowMutability},
};
use rustc_span::Span;
use std::{env, fs, path::PathBuf, process::ExitCode};

mod structural_driver;

struct Audit;
struct Scan<'tcx, 'a> {
    tcx: TyCtxt<'tcx>,
    types: &'tcx TypeckResults<'tcx>,
    owner: String,
    output: &'a mut String,
    structures: &'a mut String,
}

impl<'tcx> Scan<'tcx, '_> {
    fn world(&self, t: Ty<'tcx>) -> bool {
        let ty::Adt(adt, _) = t.peel_refs().kind() else {
            return false;
        };
        let id = adt.did();
        self.tcx.item_name(id).as_str() == "World"
            && self.tcx.crate_name(id.krate).as_str() == "anti_vs_sim"
            && self.tcx.def_path(id).to_string_no_crate_verbose() == "::ecs::world::World"
    }

    fn emit(&mut self, span: Span, mode: &str, path: &str, callee: &str) {
        use std::fmt::Write;
        let loc = self
            .tcx
            .sess
            .source_map()
            .lookup_char_pos(span.source_callsite().lo());
        let file = loc.file.name.prefer_local_unconditionally();
        writeln!(
            self.output,
            "{file}\t{}\t{}\t{}\t{}\t{mode}\t{path}\t{callee}",
            loc.line,
            loc.col.0 + 1,
            self.owner,
            span.from_expansion()
        )
        .unwrap();
    }

    // Only these concrete, first-party table operations yield a row here.
    // In particular, a .clone(), map(), or iteration over a detached table
    // does not continue the World path.
    fn row(&self, e: &'tcx Expr<'tcx>, ops: &[&str]) -> Option<String> {
        let E::MethodCall(_, recv, _, _) = e.kind else {
            return None;
        };
        let method = self.types.type_dependent_def_id(e.hir_id)?;
        if !ops.contains(&self.tcx.item_name(method).as_str()) {
            return None;
        }
        let base = self.origin(recv)?;
        if self.tcx.crate_name(method.krate).as_str() == "core"
            && matches!(
                self.types.expr_ty_adjusted(recv).peel_refs().kind(),
                ty::Slice(_)
            )
            && matches!(
                self.tcx.item_name(method).as_str(),
                "iter" | "iter_mut" | "first" | "first_mut" | "last" | "last_mut"
            )
        {
            return Some(format!("{base}[]"));
        }
        if self.tcx.crate_name(method.krate).as_str() != "anti_vs_sim" {
            return None;
        }
        let ty::Adt(adt, _) = self.types.expr_ty_adjusted(recv).peel_refs().kind() else {
            return None;
        };
        let table = adt.did();
        if self.tcx.crate_name(table.krate).as_str() != "anti_vs_sim"
            || !self.tcx.item_name(table).as_str().ends_with("Table")
            || !self
                .tcx
                .def_path(table)
                .to_string_no_crate_verbose()
                .starts_with(&format!("::ecs::{base}::"))
        {
            return None;
        }
        Some(format!("{base}[]"))
    }

    // Some(binding) in if-let, let-else or the compiler's desugared for loop.
    // A for loop has two matches: next() and the enclosing into_iter(head).
    fn selected(&self, id: hir::HirId, pat: &'tcx hir::Pat<'tcx>) -> Option<String> {
        let inner = match pat.kind {
            PatKind::TupleStruct(_, [inner], _) => inner,
            // Lowering of the Some arm for Iterator::next uses Some { 0: ... }.
            PatKind::Struct(_, [field], _) if field.ident.as_str() == "0" => field.pat,
            _ => return None,
        };
        if id != inner.hir_id {
            return None;
        }
        let init = match self.tcx.parent_hir_node(pat.hir_id) {
            Node::Expr(Expr {
                kind: E::Let(local),
                ..
            }) => local.init,
            Node::LetStmt(local) => local.init?,
            Node::Arm(arm) => {
                let mut parents = self.tcx.hir_parent_iter(arm.hir_id);
                let (
                    _,
                    Node::Expr(Expr {
                        kind: E::Match(_, [_, _], hir::MatchSource::ForLoopDesugar),
                        ..
                    }),
                ) = parents.next()?
                else {
                    return None;
                };
                for (_, node) in parents {
                    if let Node::Expr(Expr {
                        kind: E::Match(iter, [_], hir::MatchSource::ForLoopDesugar),
                        ..
                    }) = node
                    {
                        let E::Call(_, [head]) = iter.kind else {
                            return None;
                        };
                        return self.row(head, &["iter", "iter_mut", "others", "others_mut"]);
                    }
                }
                return None;
            }
            _ => return None,
        };
        self.row(
            init,
            &["get", "get_mut", "first", "first_mut", "last", "last_mut"],
        )
    }

    // Resolve by binding HirId, not name. Copies and arbitrary call results
    // don't inherit the backing place. Shadowed locals have different ids.
    fn origin(&self, e: &'tcx Expr<'tcx>) -> Option<String> {
        match e.kind {
            E::Field(base, name) if self.world(self.types.expr_ty_adjusted(base)) => {
                Some(name.to_string())
            }
            E::Field(base, name) => Some(format!("{}.{name}", self.origin(base)?)),
            E::Index(base, ..) => Some(format!("{}[]", self.origin(base)?)),
            E::AddrOf(_, _, inner) | E::Unary(UnOp::Deref, inner) => self.origin(inner),
            E::MethodCall(..) => self.row(e, &["row", "row_mut"]),
            E::Path(q) => {
                let hir::def::Res::Local(id) = self.types.qpath_res(&q, e.hir_id) else {
                    return None;
                };
                let parent = self.tcx.parent_hir_node(id);
                if let Node::Pat(pat) = parent {
                    return self.selected(id, pat);
                }
                if let Node::PatField(field) = parent
                    && let Node::Pat(pat) = self.tcx.parent_hir_node(field.hir_id)
                {
                    return self.selected(id, pat);
                }
                let Node::LetStmt(stmt) = parent else {
                    return None;
                };
                if !matches!(
                    stmt.pat.kind,
                    PatKind::Binding(hir::BindingMode::NONE | hir::BindingMode::MUT, _, _, None)
                ) {
                    return None;
                }
                let init = stmt.init?;
                if self.types.expr_ty(init).is_ref()
                    && let Some(place) = self.origin(init)
                {
                    return Some(place);
                }
                self.row(init, &["row", "row_mut"])
            }
            _ => None,
        }
    }

    // Follow a place through its fields, indexing and dereference. IndexMut is
    // an intermediate borrow in world.x[i] += n, not the final use. Stop at
    // value-producing calls: a returned reference needs its own alias proof.
    fn place(&mut self, e: &'tcx Expr<'tcx>, mut path: String, span: Span) {
        let mut cur = e;
        let mut mode = "read";
        let mut callee = String::new();
        loop {
            for adj in self.types.expr_adjustments(cur) {
                match adj.kind {
                    Adjust::Borrow(AutoBorrow::Ref(AutoBorrowMutability::Mut { .. }))
                    | Adjust::Borrow(AutoBorrow::RawPtr(hir::Mutability::Mut))
                    | Adjust::Borrow(AutoBorrow::Pin(hir::Mutability::Mut))
                    | Adjust::GenericReborrow(hir::Mutability::Mut) => mode = "borrow-mut",
                    Adjust::Borrow(_) | Adjust::GenericReborrow(_) => mode = "borrow",
                    _ => (),
                }
            }
            let Node::Expr(parent) = self.tcx.parent_hir_node(cur.hir_id) else {
                break;
            };
            let is_base = |x: &Expr<'_>| x.hir_id == cur.hir_id;
            match parent.kind {
                E::Field(x, name) if is_base(x) => {
                    if path == "*" {
                        return;
                    } // (*w).field
                    path.push_str(&format!(".{name}"));
                }
                E::Index(x, ..) if is_base(x) => {
                    mode = "read";
                    path.push_str("[]");
                }
                E::Unary(UnOp::Deref, _) | E::DropTemps(_) => (),
                E::Assign(lhs, ..) if is_base(lhs) => {
                    if cur.hir_id == e.hir_id && path.starts_with('~') {
                        panic!("review reassigned row binding at {span:?}");
                    }
                    mode = "write";
                    break;
                }
                E::AssignOp(_, lhs, _) if is_base(lhs) => {
                    mode = "rmw";
                    break;
                }
                E::AddrOf(_, m, _) => {
                    mode = if m.is_mut() { "borrow-mut" } else { "borrow" };
                    cur = parent;
                    continue;
                }
                E::MethodCall(_, _, _, _) => {
                    if let Some(did) = self.types.type_dependent_def_id(parent.hir_id) {
                        callee = self.tcx.def_path_str(did);
                    }
                    break;
                }
                E::Call(f, _) => {
                    if let ty::FnDef(did, _) = self.types.expr_ty(f).kind() {
                        callee = self.tcx.def_path_str(*did);
                    } else {
                        callee = "<indirect>".into();
                    }
                    break;
                }
                _ => break,
            }
            cur = parent;
        }
        if path == "*" && mode == "read" {
            mode = match self.types.expr_ty_adjusted(e).kind() {
                ty::Ref(_, _, m) if m.is_mut() => "borrow-mut",
                ty::Ref(..) => "borrow",
                _ => "value",
            }
        }
        self.emit(span, mode, &path, &callee);
    }
}

impl<'tcx> Visitor<'tcx> for Scan<'tcx, '_> {
    fn visit_body(&mut self, body: &hir::Body<'tcx>) {
        for param in body.params {
            let t = self.types.pat_ty(param.pat);
            if self.world(t) {
                let mode = match t.kind() {
                    ty::Ref(_, _, m) if m.is_mut() => "param-mut",
                    ty::Ref(..) => "param-ref",
                    _ => "param-value",
                };
                self.emit(param.span, mode, "*", "");
            }
        }
        intravisit::walk_body(self, body);
    }

    fn visit_expr(&mut self, e: &'tcx Expr<'tcx>) {
        self.structural(e);
        let ty = self.types.expr_ty(e);
        match e.kind {
            E::Field(base, name) if self.world(self.types.expr_ty_adjusted(base)) => {
                self.place(e, name.to_string(), name.span);
            }
            E::Struct(_, fields, tail) if self.world(ty) => {
                assert!(
                    matches!(tail, hir::StructTailExpr::None),
                    "review World update syntax"
                );
                for f in fields {
                    self.emit(f.ident.span, "init", f.ident.as_str(), "");
                }
            }
            E::Path(_) | E::Field(..) | E::Index(..) | E::Call(..) | E::MethodCall(..)
                if self.world(ty) =>
            {
                // A field projection is already accounted for at the member.
                if !matches!(
                    self.tcx.parent_hir_node(e.hir_id),
                    Node::Expr(Expr {
                        kind: E::Field(..),
                        ..
                    })
                ) {
                    self.place(e, "*".into(), e.span);
                }
            }
            E::Path(_) => {
                if let Some(origin) = self.origin(e) {
                    self.place(e, format!("~{origin}"), e.span);
                }
            }
            E::MethodCall(..)
                if matches!(
                    self.tcx.parent_hir_node(e.hir_id),
                    Node::Expr(Expr {
                        kind: E::Field(..) | E::Index(..) | E::Unary(UnOp::Deref, _),
                        ..
                    })
                ) =>
            {
                if let Some(origin) = self.origin(e) {
                    self.place(e, format!("~{origin}"), e.span);
                }
            }
            _ => (),
        }
        intravisit::walk_expr(self, e);
    }

    fn visit_pat(&mut self, p: &'tcx hir::Pat<'tcx>) {
        if let PatKind::Struct(_, fields, _) = p.kind
            && self.world(self.types.pat_ty(p))
        {
            for f in fields {
                let mode = if matches!(f.pat.kind, PatKind::Wild) {
                    "shape"
                } else {
                    "pattern-review"
                };
                self.emit(f.ident.span, mode, f.ident.as_str(), "");
            }
        }
        intravisit::walk_pat(self, p);
    }
}

impl Callbacks for Audit {
    fn after_analysis<'tcx>(&mut self, _: &interface::Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        let mut output = String::new();
        let mut structures = String::new();
        for id in tcx.hir_body_owners() {
            let mut scan = Scan {
                tcx,
                types: tcx.typeck(id),
                owner: tcx.def_path_str(id),
                output: &mut output,
                structures: &mut structures,
            };
            scan.visit_body(tcx.hir_body_owned_by(id));
        }
        let args: Vec<_> = env::args().collect();
        let suffix = args
            .iter()
            .find_map(|s| s.strip_prefix("extra-filename="))
            .unwrap();
        let name = tcx.crate_name(hir::def_id::LOCAL_CRATE);
        let out = PathBuf::from(env::var_os("WORLD_AUDIT_DIR").unwrap());
        fs::write(out.join(format!("{name}{suffix}.tsv")), output).unwrap();
        fs::write(out.join(format!("{name}{suffix}.structural.tsv")), structures).unwrap();
        Compilation::Continue
    }
}

fn main() -> ExitCode {
    // Cargo supplies the real rustc as argv[1], including for --print probes.
    let mut args: Vec<_> = env::args().skip(1).collect();
    args.extend(["--sysroot".into(), env::var("WORLD_SYSROOT").unwrap()]);
    rustc_driver::catch_with_exit_code(|| rustc_driver::run_compiler(&args, &mut Audit))
}
