use rustc_attr_ir::{LangItem, find_attr};
use rustc_data_structures::fx::FxHashSet;
use rustc_hir::def::DefKind;
use rustc_middle::mir::{Body, TerminatorKind};
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{DUMMY_SP, Ident, Span};

use crate::{MirLint, diagnostics};

pub(super) struct CheckFnColors;

// FIXME: Check attrs of trait fn declaration too

impl<'tcx> MirLint<'tcx> for CheckFnColors {
    fn run_lint(&self, tcx: TyCtxt<'tcx>, body: &Body<'tcx>) {
        let def_id = body.source.def_id().expect_local();

        let (DefKind::Fn | DefKind::AssocFn) = tcx.def_kind(def_id) else { return };

        let Some(checks) = find_attr!(tcx, def_id, RustcColorReject(checks) => checks) else {
            return;
        };

        // FIXME: Don't reveal opaques
        let typing_env = ty::TypingEnv::post_analysis(tcx, def_id);

        for (check, span) in checks {
            let mut search = ColorFinder {
                tcx,
                check,
                typing_env,
                // The checked fn itself should never be recursed into,
                // as we do not recurse fns marked with `color_reject`
                seen: Default::default(),
            };
            if let Err(site) = search.visit_mir_body(body) {
                tcx.dcx().emit_err(diagnostics::DisallowedFnColor {
                    rejection_span: *span,
                    fn_span: tcx.item_ident(def_id).span,
                    callsite_span: site,
                    color: check.clone(),
                });
            }
        }
    }
}

struct ColorFinder<'tcx> {
    tcx: TyCtxt<'tcx>,
    check: &'tcx Ident,
    typing_env: ty::TypingEnv<'tcx>,
    seen: FxHashSet<ty::Instance<'tcx>>,
    //recursion_limit: Limit,
}
impl<'tcx> ColorFinder<'tcx> {
    fn visit_inst(&mut self, inst: ty::Instance<'tcx>, span: Span) -> Result<(), Span> {
        if !self.seen.insert(inst) {
            return Ok(());
        }

        if !self.tcx.is_mir_available(inst.def.def_id()) {
            return Err(span);
        }

        // FIXME: This gets optimized MIR
        let body = self.tcx.instance_mir(inst.def);

        let body = inst.instantiate_mir_and_normalize_erasing_regions(
            self.tcx,
            self.typing_env,
            ty::EarlyBinder::bind(self.tcx, body.clone()),
        );
        self.visit_mir_body(&body)
    }

    fn visit_mir_body(&mut self, body: &Body<'tcx>) -> Result<(), Span> {
        for data in body.basic_blocks.iter() {
            let term = data.terminator();
            let term_span = term.source_info.span;
            match &term.kind {
                TerminatorKind::Goto { .. }
                | TerminatorKind::SwitchInt { .. }
                | TerminatorKind::UnwindResume
                | TerminatorKind::UnwindTerminate { .. }
                | TerminatorKind::Return
                | TerminatorKind::CoroutineDrop
                | TerminatorKind::FalseEdge { .. }
                | TerminatorKind::Yield { .. }
                | TerminatorKind::Unreachable => {}

                TerminatorKind::Assert { .. }
                | TerminatorKind::FalseUnwind { .. }
                | TerminatorKind::InlineAsm { .. } => return Err(term_span),

                TerminatorKind::Drop { place, .. } => {
                    let Ok(Some(inst)) = ty::Instance::try_resolve(
                        self.tcx,
                        body.typing_env(self.tcx),
                        self.tcx.require_lang_item(LangItem::DropGlue, DUMMY_SP),
                        self.tcx.mk_args(&[place.ty(body, self.tcx).ty.into()]),
                    ) else {
                        return Err(term_span);
                    };

                    self.visit_inst(inst, term_span)?;
                }
                TerminatorKind::Call { func, fn_span, .. }
                | TerminatorKind::TailCall { func, fn_span, .. } => {
                    self.visit_call(body, func.ty(body, self.tcx), *fn_span)?;
                }
            }
        }

        Ok(())
    }

    fn visit_call(&mut self, body: &Body<'tcx>, callee: Ty<'tcx>, span: Span) -> Result<(), Span> {
        match *callee.kind() {
            ty::FnDef(def_id, args) => {
                for attrs in [
                    find_attr!(self.tcx, def_id, RustcColorErase(attrs) => attrs),
                    find_attr!(self.tcx, def_id, RustcColorReject(attrs) => attrs),
                ] {
                    if let Some(attrs) = attrs
                        && attrs.iter().any(|(col, _)| self.check == col)
                    {
                        // the color was erased, or is checked independently
                        return Ok(());
                    }
                }

                let Ok(Some(inst)) = ty::Instance::try_resolve(
                    self.tcx,
                    // FIXME: self.typing_env? What exactly does TypingEnv even do lol
                    body.typing_env(self.tcx),
                    def_id,
                    // FIXME: Is it ok to skip the binder here?
                    args.skip_binder(),
                ) else {
                    return Err(span);
                };
                self.visit_inst(inst, span)
            }

            ty::Closure(def_id, args) => {
                let inst =
                    ty::Instance::resolve_closure(self.tcx, def_id, args, ty::ClosureKind::FnOnce);
                self.visit_inst(inst, span)
            }

            // FIXME: CoroutineClosures do nothing but move their args into a coroutine on call, right?
            ty::CoroutineClosure(_, _) => Ok(()),

            _ => Err(span),
        }
    }
}
