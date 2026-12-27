//! S01.3: structural inventory is not restricted to paths rooted in World.
//! Collect candidates, not claims of mutation. In particular a mutable
//! receiver may only give a payload view, and a result may be detached.
use super::{E, Expr, Scan, Span, Ty, UnOp, ty};
use std::fmt::Write;

impl<'tcx> Scan<'tcx, '_> {
    fn storage(&self, t: Ty<'tcx>) -> Option<String> {
        let ty::Adt(adt, _) = t.peel_refs().kind() else {
            return None;
        };
        let id = adt.did();
        if self.tcx.crate_name(id.krate).as_str() != "anti_vs_sim" {
            return None;
        }
        // Match actual type identity, not receiver spelling or method name.
        // SimulationColumns is the private second half of MobTable.
        let name = self.tcx.item_name(id);
        if !name.as_str().ends_with("Table")
            && !matches!(name.as_str(), "VisibleMobs" | "SimulationColumns")
        {
            return None;
        }
        let path = self.tcx.def_path(id).to_string_no_crate_verbose();
        path.starts_with("::ecs::").then_some(path)
    }

    // The packed newtype has a Vec in field 0; the two mob halves use
    // private Vec fields directly. Do not turn indexed payload writes or
    // other projections into structural changes.
    fn column(&self, mut e: &'tcx Expr<'tcx>) -> Option<(String, String)> {
        while let E::AddrOf(_, _, inner) | E::Unary(UnOp::Deref, inner) = e.kind {
            e = inner;
        }
        let E::Field(base, field) = e.kind else {
            return None;
        };
        if field.as_str() == "0" {
            let ty::Adt(adt, _) = self.types.expr_ty(base).peel_refs().kind() else {
                return None;
            };
            let id = adt.did();
            if self.tcx.crate_name(id.krate).as_str() != "anti_vs_sim"
                || self.tcx.def_path(id).to_string_no_crate_verbose() != "::ecs::table::Column"
            {
                return None;
            }
            return self.column(base);
        }
        let storage = self.storage(self.types.expr_ty_adjusted(base))?;
        Some((storage, field.to_string()))
    }

    fn structural_event(&mut self, span: Span, mode: &str, table: &str, field: &str, op: &str) {
        let loc = self.tcx.sess.source_map().lookup_char_pos(span.source_callsite().lo());
        let file = loc.file.name.prefer_local_unconditionally();
        writeln!(
            self.structures,
            "{file}\t{}\t{}\t{}\t{}\t{mode}\t{table}\t{field}\t{op}",
            loc.line,
            loc.col.0 + 1,
            self.owner,
            span.from_expansion()
        )
        .unwrap();
    }

    fn structural_operand(&mut self, e: &'tcx Expr<'tcx>, mode: &str, op: &str) {
        let t = self.types.expr_ty_adjusted(e);
        if mode != "assign" && !matches!(t.kind(), ty::Ref(_, _, m) if m.is_mut()) {
            return;
        }
        if let Some(table) = self.storage(t) {
            self.structural_event(e.span, mode, &table, "", op);
        } else if let Some((table, field)) = self.column(e) {
            self.structural_event(e.span, mode, &table, &field, op);
        }
    }

    pub(super) fn structural(&mut self, e: &'tcx Expr<'tcx>) {
        match e.kind {
            E::Assign(lhs, ..) | E::AssignOp(_, lhs, _) => {
                self.structural_operand(lhs, "assign", "");
            }
            E::AddrOf(_, m, arg) if m.is_mut() => {
                if let Some((table, field)) = self.column(arg) {
                    self.structural_event(arg.span, "expose", &table, &field, "");
                }
            }
            E::Struct(_, fields, _) => {
                if let Some(table) = self.storage(self.types.expr_ty(e)) {
                    self.structural_event(e.span, "literal", &table, "", "");
                }
                for f in fields {
                    let t = self.types.expr_ty_adjusted(f.expr);
                    if !matches!(t.kind(), ty::Ref(..))
                        && let Some(table) = self.storage(t)
                    {
                        self.structural_event(f.ident.span, "init", &table, "", f.ident.as_str());
                    }
                }
            }
            E::MethodCall(_, _, _, _) | E::Call(..) => {
                let (recv, args, method) = match e.kind {
                    E::MethodCall(_, recv, args, _) => {
                        (Some(recv), args, self.types.type_dependent_def_id(e.hir_id))
                    }
                    E::Call(f, args) => {
                        let id = match self.types.expr_ty(f).kind() {
                            ty::FnDef(id, _) => Some(*id),
                            _ => None,
                        };
                        (None, args, id)
                    }
                    _ => unreachable!(),
                };
                let ty = self.types.expr_ty(e);
                let result = (!matches!(ty.kind(), ty::Ref(..))).then(|| self.storage(ty)).flatten();
                let mutable = |x| {
                    matches!(self.types.expr_ty_adjusted(x).kind(), ty::Ref(_, _, m) if m.is_mut())
                };
                if result.is_none() && !recv.is_some_and(mutable) && !args.iter().any(mutable) {
                    return;
                }
                let op = method.map_or_else(|| "<indirect>".into(), |id| self.tcx.def_path_str(id));
                if let Some(r) = recv {
                    self.structural_operand(r, "receiver", &op);
                }
                for arg in args {
                    self.structural_operand(arg, "argument", &op);
                }
                if let Some(table) = result {
                    self.structural_event(e.span, "result", &table, "", &op);
                }
            }
            _ => (),
        }
    }
}
