//! `TEQUILA_LOOP_TAILS`: duplicate side-entered join tails inside loops before
//! `single_latches()` so AMD's DXIL compiler sees structured single-entry loop
//! regions without per-lane join flags.
//!
//! Safety guarantees:
//! - Bails out cleanly on irreducible CFGs or when growth exceeds `+25%`
//!   (`TAILS_GROWTH = 4`) or `TAILS_ROUNDS = 1024`, rolling back `insts`,
//!   `blocks`, `consts`, and `const_ids` atomically.
//! - Refuses to duplicate non-`dx.op.*` calls, `Attr::NoDuplicate`,
//!   wave/quad/deriv/barrier/calculateLOD/allocateRayQuery intrinsics,
//!   non-constant opcodes, and convergent/atomic/handle opcodes (including
//!   `allocateRayQuery` = 178).
//! - Only phi-joins escaping `TypeDef::Int(_) | TypeDef::Float | TypeDef::Double`
//!   values, rejects values referenced in `MdDef::Value` metadata, and rejects
//!   intra-block phi cycles.
//! - Reconstructs SSA (Braun et al. over sealed CFGs) and eliminates trivial
//!   phis when duplicated definitions escape their block.

use std::collections::HashSet;

use super::{Attr, Block, FxHashMap, Inst, MdDef, Module, Op, Term, Ty, TypeDef, V, for_each_operand, map_operands, successors};

const NONE: usize = usize::MAX;
const TAILS_GROWTH: usize = 4; // +25% max instruction growth
const TAILS_ROUNDS: usize = 1024;

struct Candidate {
    block: usize,
    lines: usize,
    read_below: bool,
    escaping: Vec<u32>,
}

fn is_phi_joinable(def: &TypeDef) -> bool {
    matches!(def, TypeDef::Int(_) | TypeDef::Float | TypeDef::Double)
}

fn is_shared_dx_opcode(k: i64) -> bool {
    matches!(
        k,
        60 | 61
            | 64
            | 80
            | 81
            | 83..=86
            | 110..=123
            | 165..=168
            | 173..=175
            | 178
            | 222
            | 244..=246
            | 255
    )
}

fn is_restricted_dx_prefix(suffix: &str) -> bool {
    suffix.starts_with("wave")
        || suffix.starts_with("quad")
        || suffix.starts_with("deriv")
        || suffix.starts_with("barrier")
        || suffix.starts_with("calculateLOD")
        || suffix.starts_with("allocateRayQuery")
}

/// Euler-tour dominator tree for O(1) dominance queries.
struct DomTree {
    enter: Vec<u32>,
    leave: Vec<u32>,
}

impl DomTree {
    fn build(rpo: &[usize], idom: &[usize], n: usize) -> Self {
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
        for &b in rpo.iter().skip(1) {
            let d = idom[b];
            if d != NONE && d != b {
                children[d].push(b);
            }
        }
        let mut enter = vec![0u32; n];
        let mut leave = vec![0u32; n];
        let mut timer = 1u32;
        if let Some(&root) = rpo.first() {
            let mut stack = vec![(root, 0usize)];
            enter[root] = timer;
            timer += 1;
            while let Some((u, idx)) = stack.last_mut() {
                let u = *u;
                if *idx < children[u].len() {
                    let c = children[u][*idx];
                    *idx += 1;
                    enter[c] = timer;
                    timer += 1;
                    stack.push((c, 0));
                } else {
                    leave[u] = timer;
                    stack.pop();
                }
            }
        }
        Self { enter, leave }
    }

    #[inline]
    fn dominates(&self, a: usize, b: usize) -> bool {
        self.enter[a] != 0 && self.enter[b] != 0 && self.enter[a] <= self.enter[b] && self.leave[b] <= self.leave[a]
    }
}

/// Reverse-CFG Cooper-Harvey-Kennedy immediate post-dominators from a synthetic
/// `exit = n` node connected to every reachable `Term::Ret` block.
fn post_dominators(rpo: &[usize], blocks: &[Block], n: usize) -> Vec<usize> {
    let exit = n;
    let total = n + 1;
    let mut rev_succs: Vec<Vec<usize>> = vec![Vec::new(); total];
    let mut reachable = vec![false; n];
    for &b in rpo {
        reachable[b] = true;
    }
    for &b in rpo {
        match blocks[b].term {
            Some(Term::Ret) | None => rev_succs[exit].push(b),
            Some(Term::Br(t)) => rev_succs[t].push(b),
            Some(Term::CondBr(_, t, f)) => {
                rev_succs[t].push(b);
                if f != t {
                    rev_succs[f].push(b);
                }
            }
        }
    }
    // Reverse-CFG RPO from `exit`.
    let mut seen = vec![false; total];
    let mut post = Vec::with_capacity(total);
    let mut stack = vec![(exit, 0usize)];
    seen[exit] = true;
    while let Some(top) = stack.last_mut() {
        let (u, k) = *top;
        top.1 += 1;
        if let Some(&s) = rev_succs[u].get(k) {
            if !seen[s] {
                seen[s] = true;
                stack.push((s, 0));
            }
        } else {
            post.push(u);
            stack.pop();
        }
    }
    post.reverse();
    let rev_rpo = post;
    let mut order = vec![NONE; total];
    for (i, &u) in rev_rpo.iter().enumerate() {
        order[u] = i;
    }
    // Reverse-CFG preds of `u` are forward successors of `u` (or `exit` for Ret).
    let mut ipdom = vec![NONE; total];
    ipdom[exit] = exit;
    let mut changed = true;
    while changed {
        changed = false;
        for &u in rev_rpo.iter().skip(1) {
            if u >= n || !reachable[u] {
                continue;
            }
            let mut new = NONE;
            let mut consider = |p: usize| {
                if ipdom[p] == NONE {
                    return;
                }
                new = if new == NONE {
                    p
                } else {
                    let (mut x, mut y) = (p, new);
                    while x != y {
                        while order[x] > order[y] {
                            x = ipdom[x];
                        }
                        while order[y] > order[x] {
                            y = ipdom[y];
                        }
                    }
                    x
                };
            };
            match blocks[u].term {
                Some(Term::Ret) | None => consider(exit),
                Some(Term::Br(t)) => consider(t),
                Some(Term::CondBr(_, t, f)) => {
                    consider(t);
                    if f != t {
                        consider(f);
                    }
                }
            }
            if new != ipdom[u] {
                ipdom[u] = new;
                changed = true;
            }
        }
    }
    ipdom
}

impl Module {
    /// Duplicate side-entered join tails inside loops so AMD's DXIL compiler
    /// sees single-entry loop regions without per-lane join flags.
    /// Returns the number of duplicated tail blocks (`0` if none or rolled back).
    pub fn duplicate_loop_tails(&mut self) -> usize {
        if self.blocks.is_empty() {
            return 0;
        }
        let base_lines = self.reachable_line_count();
        let budget = base_lines.saturating_add(base_lines / TAILS_GROWTH);

        // Snapshot before first modification for atomic all-or-nothing rollback.
        let mut snapshot: Option<(Vec<Inst>, Vec<Block>, usize)> = None;
        let mut duplicated = 0usize;

        for round in 0..TAILS_ROUNDS {
            let Some(candidates) = self.find_tail_candidates() else {
                // Irreducible CFG: roll back any earlier rounds cleanly.
                if let Some((insts, blocks, consts_len)) = snapshot {
                    self.restore_snapshot(insts, blocks, consts_len);
                }
                return 0;
            };
            let Some(cand) = candidates.into_iter().next() else {
                return duplicated;
            };
            let preds = self.reachable_preds_of(cand.block);
            if preds.len() <= 1 {
                continue;
            }
            // Conservative growth check: duplicating `body` into `k` predecessors
            // adds `(k - 1) * body.len()` instructions.
            let added = (preds.len() - 1).saturating_mul(self.blocks[cand.block].body.len());
            let cur_lines = self.reachable_line_count();
            if cur_lines.saturating_add(added) > budget {
                if let Some((insts, blocks, consts_len)) = snapshot {
                    self.restore_snapshot(insts, blocks, consts_len);
                }
                return 0;
            }
            if round == TAILS_ROUNDS - 1 {
                if let Some((insts, blocks, consts_len)) = snapshot {
                    self.restore_snapshot(insts, blocks, consts_len);
                }
                return 0;
            }
            if snapshot.is_none() {
                snapshot = Some((self.insts.clone(), self.blocks.clone(), self.consts.len()));
            }
            if self.copy_tail_into_predecessors(cand, &preds) {
                duplicated += 1;
            }
        }
        // Hit TAILS_ROUNDS cap with work possibly remaining: roll back cleanly.
        if let Some((insts, blocks, consts_len)) = snapshot {
            self.restore_snapshot(insts, blocks, consts_len);
        }
        0
    }

    fn restore_snapshot(&mut self, insts: Vec<Inst>, blocks: Vec<Block>, consts_len: usize) {
        self.insts = insts;
        self.blocks = blocks;
        self.consts.truncate(consts_len);
        self.const_ids.retain(|_, v| (*v as usize) < consts_len);
    }

    fn reachable_line_count(&self) -> usize {
        let (rpo, _, _) = self.analyze();
        rpo.iter()
            .map(|&b| self.blocks[b].phis.len() + self.blocks[b].body.len())
            .sum()
    }

    fn reachable_preds_of(&self, target: usize) -> Vec<usize> {
        let (_, preds, _) = self.analyze();
        preds[target].clone()
    }

    fn is_non_duplicable(&self, inst_id: u32) -> bool {
        let inst = &self.insts[inst_id as usize];
        let Op::Call(f, args) = &inst.op else {
            return false;
        };
        let func = &self.funcs[*f as usize];
        if func.attr == Some(Attr::NoDuplicate) {
            return true;
        }
        let Some(suffix) = func.name.strip_prefix("dx.op.") else {
            return true;
        };
        if is_restricted_dx_prefix(suffix) {
            return true;
        }
        let Some(opcode) = args.first().and_then(|&v| self.int_value(v)) else {
            return true;
        };
        is_shared_dx_opcode(opcode)
    }

    fn md_inst_refs(&self) -> HashSet<u32> {
        let mut refs = HashSet::new();
        for md in &self.mds {
            if let MdDef::Value(_, V::Inst(id)) = *md {
                refs.insert(id);
            }
        }
        refs
    }

    /// Returns `None` on irreducible CFG, or `Some(candidates)` sorted by
    /// `(lines, rpo_num[block])`.
    fn find_tail_candidates(&self) -> Option<Vec<Candidate>> {
        let n = self.blocks.len();
        let (rpo, preds, idom) = self.analyze();
        let mut rpo_num = vec![NONE; n];
        for (i, &b) in rpo.iter().enumerate() {
            rpo_num[b] = i;
        }
        let dom = DomTree::build(&rpo, &idom, n);

        // Identify natural loops and verify CFG reducibility.
        let mut header = vec![false; n];
        let mut latch = vec![false; n];
        let mut loop_latches: FxHashMap<usize, Vec<usize>> = FxHashMap::default();
        for &b in &rpo {
            for &s in self.successors(b).iter() {
                if rpo_num[s] != NONE && rpo_num[s] <= rpo_num[b] {
                    if !dom.dominates(s, b) {
                        // Irreducible CFG: bail out cleanly.
                        return None;
                    }
                    header[s] = true;
                    latch[b] = true;
                    loop_latches.entry(s).or_default().push(b);
                }
            }
        }
        if loop_latches.is_empty() {
            return Some(Vec::new());
        }

        // Build loop membership and innermost loop header per block.
        let mut loops: Vec<(usize, Vec<bool>, usize)> = Vec::new();
        for (&h, latches) in &loop_latches {
            let mut body = vec![false; n];
            body[h] = true;
            let mut work = Vec::new();
            let mut size = 1usize;
            for &q in latches {
                if !body[q] {
                    body[q] = true;
                    size += 1;
                    work.push(q);
                }
            }
            while let Some(x) = work.pop() {
                for &p in &preds[x] {
                    if rpo_num[p] != NONE && !body[p] {
                        body[p] = true;
                        size += 1;
                        work.push(p);
                    }
                }
            }
            loops.push((h, body, size));
        }
        // Sort largest -> smallest so last loop covering a block is innermost.
        loops.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| rpo_num[a.0].cmp(&rpo_num[b.0])));
        let mut inner = vec![NONE; n];
        let mut loop_of_header: FxHashMap<usize, usize> = FxHashMap::default();
        for (li, (h, body, _)) in loops.iter().enumerate() {
            loop_of_header.insert(*h, li);
            for (b, &in_loop) in body.iter().enumerate() {
                if in_loop {
                    inner[b] = *h;
                }
            }
        }
        let within = |b: usize, l: usize| -> bool {
            loop_of_header
                .get(&l)
                .is_some_and(|&li| loops[li].1[b])
        };

        // Preserve empty single-predecessor latches folded by `Module::write`.
        let is_folded_latch = |from: usize, succ: usize| -> bool {
            self.blocks[succ].phis.is_empty()
                && self.blocks[succ].body.is_empty()
                && preds[succ].len() == 1
                && preds[succ][0] == from
                && latch[succ]
                && matches!(self.blocks[succ].term, Some(Term::Br(h)) if header[h])
        };

        let ipdom = post_dominators(&rpo, &self.blocks, n);
        let exit = n;
        let mut side_entered: HashSet<usize> = HashSet::new();

        for &b in &rpo {
            if inner[b] == NONE {
                continue;
            }
            let Some(Term::CondBr(_, t, f)) = self.blocks[b].term else {
                continue;
            };
            if t == f {
                continue;
            }
            let pd = ipdom[b];
            if pd == NONE || pd == exit || inner[pd] != inner[b] {
                continue;
            }
            // Walk forward region `[t, f]` bounded by `pd` (excluding back-edges).
            let mut in_region = vec![false; n];
            let mut work = Vec::new();
            for start in [t, f] {
                if start != pd && !dom.dominates(start, b) && !in_region[start] {
                    in_region[start] = true;
                    work.push(start);
                }
            }
            while let Some(u) = work.pop() {
                for &s in self.successors(u).iter() {
                    if s != pd && rpo_num[s] != NONE && !dom.dominates(s, u) && !in_region[s] {
                        in_region[s] = true;
                        work.push(s);
                    }
                }
            }
            for (x, &mem) in in_region.iter().enumerate() {
                if !mem {
                    continue;
                }
                if preds[x].iter().any(|&p| p != b && !in_region[p]) {
                    side_entered.insert(x);
                }
            }
        }

        if side_entered.is_empty() {
            return Some(Vec::new());
        }

        let md_refs = self.md_inst_refs();
        let mut cands = Vec::new();

        // Precompute which instructions are used outside their defining block.
        let mut used_outside: HashSet<u32> = HashSet::new();
        for &b in &rpo {
            let blk = &self.blocks[b];
            for &id in blk.phis.iter().chain(blk.body.iter()) {
                for_each_operand(&self.insts[id as usize].op, |v| {
                    if let V::Inst(u) = v {
                        if !blk.phis.contains(&u) && !blk.body.contains(&u) {
                            used_outside.insert(u);
                        }
                    }
                });
            }
            if let Some(Term::CondBr(V::Inst(u), ..)) = blk.term {
                if !blk.phis.contains(&u) && !blk.body.contains(&u) {
                    used_outside.insert(u);
                }
            }
        }

        for x in side_entered {
            // Loop/CFG eligibility.
            let l = inner[x];
            if x == 0 || preds[x].len() <= 1 || l == NONE || header[x] || latch[x] {
                continue;
            }
            // Reject duplicate-target terminators in `x` or preds of `x`.
            if matches!(self.blocks[x].term, Some(Term::CondBr(_, t, f)) if t == f) {
                continue;
            }
            if preds[x]
                .iter()
                .any(|&p| matches!(self.blocks[p].term, Some(Term::CondBr(_, t, f)) if t == f && t == x))
            {
                continue;
            }
            let succs_ok = self
                .successors(x)
                .iter()
                .all(|&s| s != x && within(s, l) && !is_folded_latch(x, s));
            if !succs_ok {
                continue;
            }
            if preds[x].iter().any(|&p| inner[p] != l) {
                continue;
            }

            let blk = &self.blocks[x];
            // Validate instructions are safe to duplicate.
            if blk.body.iter().any(|&id| self.is_non_duplicable(id)) {
                continue;
            }

            // Validate phis: every reachable pred present, no intra-block phi cycle.
            let phi_set: HashSet<u32> = blk.phis.iter().copied().collect();
            let mut phis_ok = true;
            for &pid in &blk.phis {
                let Op::Phi(ref inc) = self.insts[pid as usize].op else {
                    phis_ok = false;
                    break;
                };
                for &p in &preds[x] {
                    match inc.iter().find(|&&(_, from)| from == p) {
                        Some(&(val, _)) => {
                            if let V::Inst(u) = val {
                                if phi_set.contains(&u) {
                                    phis_ok = false;
                                    break;
                                }
                            }
                        }
                        None => {
                            phis_ok = false;
                            break;
                        }
                    }
                }
                if !phis_ok {
                    break;
                }
            }
            if !phis_ok {
                continue;
            }

            // Validate escaping values: not in metadata, joinable scalar types only.
            let mut escaping = Vec::new();
            let mut esc_ok = true;
            for &id in blk.phis.iter().chain(blk.body.iter()) {
                if md_refs.contains(&id) {
                    esc_ok = false;
                    break;
                }
                if used_outside.contains(&id) {
                    let ty = self.insts[id as usize].ty;
                    if !is_phi_joinable(&self.types[ty.0 as usize]) {
                        esc_ok = false;
                        break;
                    }
                    escaping.push(id);
                }
            }
            if !esc_ok {
                continue;
            }

            let read_below = !escaping.is_empty();
            let lines = blk.phis.len() + blk.body.len();
            cands.push(Candidate {
                block: x,
                lines,
                read_below,
                escaping,
            });
        }

        cands.sort_by_key(|c| (c.lines, rpo_num[c.block]));
        Some(cands)
    }

    fn copy_tail_into_predecessors(&mut self, cand: Candidate, preds: &[usize]) -> bool {
        let x = cand.block;
        let orig_phis = std::mem::take(&mut self.blocks[x].phis);
        let orig_body = std::mem::take(&mut self.blocks[x].body);
        let Some(orig_term) = self.blocks[x].term.replace(Term::Ret) else {
            return false;
        };

        // Record each phi's incoming map before cloning.
        let mut phi_incoming: Vec<(u32, Vec<(V, usize)>)> = Vec::with_capacity(orig_phis.len());
        for &pid in &orig_phis {
            if let Op::Phi(ref inc) = self.insts[pid as usize].op {
                phi_incoming.push((pid, inc.clone()));
            }
        }

        let mut new_preds: Vec<(usize, FxHashMap<u32, V>)> = Vec::with_capacity(preds.len());
        for &q in preds {
            let dst = match self.blocks[q].term {
                Some(Term::Br(t)) if t == x => q,
                Some(Term::CondBr(c, t, f)) => {
                    let nb = self.new_block();
                    let nt = if t == x { nb } else { t };
                    let nf = if f == x { nb } else { f };
                    self.blocks[q].term = Some(Term::CondBr(c, nt, nf));
                    nb
                }
                _ => continue,
            };

            let mut val_map: FxHashMap<u32, V> = FxHashMap::default();
            for (pid, inc) in &phi_incoming {
                if let Some(&(v, _)) = inc.iter().find(|&&(_, from)| from == q) {
                    val_map.insert(*pid, v);
                }
            }
            for &id in &orig_body {
                let ty = self.insts[id as usize].ty;
                let mut op = self.insts[id as usize].op.clone();
                map_operands(&mut op, |v| {
                    if let V::Inst(u) = *v {
                        if let Some(&mapped) = val_map.get(&u) {
                            *v = mapped;
                        }
                    }
                });
                let new_id = self.insts.len() as u32;
                self.insts.push(Inst { ty, op });
                self.blocks[dst].body.push(new_id);
                val_map.insert(id, V::Inst(new_id));
            }
            let cloned_term = match orig_term {
                Term::Br(t) => Term::Br(t),
                Term::CondBr(c, t, f) => {
                    let c = match c {
                        V::Inst(u) => val_map.get(&u).copied().unwrap_or(c),
                        other => other,
                    };
                    Term::CondBr(c, t, f)
                }
                Term::Ret => Term::Ret,
            };
            self.blocks[dst].term = Some(cloned_term);
            new_preds.push((dst, val_map));
        }

        // Update immediate successor phis referencing block `x`.
        let succs = successors(Some(orig_term));
        let mut uniq_succs = Vec::with_capacity(2);
        for &s in succs.iter() {
            if !uniq_succs.contains(&s) {
                uniq_succs.push(s);
            }
        }
        for s in uniq_succs {
            let phis = self.blocks[s].phis.clone();
            for pid in phis {
                let Op::Phi(mut inc) = std::mem::replace(&mut self.insts[pid as usize].op, Op::Phi(Vec::new())) else {
                    continue;
                };
                if let Some(pos) = inc.iter().position(|&(_, from)| from == x) {
                    let (old_v, _) = inc.remove(pos);
                    for (dst, val_map) in &new_preds {
                        let mapped = match old_v {
                            V::Inst(u) => val_map.get(&u).copied().unwrap_or(old_v),
                            other => other,
                        };
                        inc.push((mapped, *dst));
                    }
                }
                self.insts[pid as usize].op = Op::Phi(inc);
            }
        }

        // Reconstruct SSA for any remaining uses of escaping definitions.
        if cand.read_below {
            let (rpo, upd_preds, _) = self.analyze();
            let mut created_phis: Vec<u32> = Vec::new();
            for orig_id in cand.escaping {
                let ty = self.insts[orig_id as usize].ty;
                let mut defs: FxHashMap<usize, V> = FxHashMap::default();
                for (dst, val_map) in &new_preds {
                    if let Some(&v) = val_map.get(&orig_id) {
                        defs.insert(*dst, v);
                    }
                }
                let mut visiting: HashSet<usize> = HashSet::new();
                // Rewrite all remaining uses of `V::Inst(orig_id)` in reachable blocks.
                for &b in &rpo {
                    let phi_ids = self.blocks[b].phis.clone();
                    for pid in phi_ids {
                        let Op::Phi(mut inc) = std::mem::replace(&mut self.insts[pid as usize].op, Op::Phi(Vec::new())) else {
                            continue;
                        };
                        for (val, from) in inc.iter_mut() {
                            if *val == V::Inst(orig_id) {
                                *val = self.read_var_for_ssa(
                                    *from,
                                    ty,
                                    &upd_preds,
                                    &mut defs,
                                    &mut visiting,
                                    &mut created_phis,
                                );
                            }
                        }
                        self.insts[pid as usize].op = Op::Phi(inc);
                    }
                    let body_ids = self.blocks[b].body.clone();
                    for id in body_ids {
                        let mut needs = false;
                        for_each_operand(&self.insts[id as usize].op, |v| {
                            if v == V::Inst(orig_id) {
                                needs = true;
                            }
                        });
                        if needs {
                            let replacement = self.read_var_for_ssa(
                                b,
                                ty,
                                &upd_preds,
                                &mut defs,
                                &mut visiting,
                                &mut created_phis,
                            );
                            map_operands(&mut self.insts[id as usize].op, |v| {
                                if *v == V::Inst(orig_id) {
                                    *v = replacement;
                                }
                            });
                        }
                    }
                    if let Some(Term::CondBr(c, t, f)) = self.blocks[b].term {
                        if c == V::Inst(orig_id) {
                            let replacement = self.read_var_for_ssa(
                                b,
                                ty,
                                &upd_preds,
                                &mut defs,
                                &mut visiting,
                                &mut created_phis,
                            );
                            self.blocks[b].term = Some(Term::CondBr(replacement, t, f));
                        }
                    }
                }
            }
            self.eliminate_trivial_phis(&rpo, &mut created_phis);
        }

        true
    }

    /// Braun et al. SSA lookup over the complete (sealed) CFG.
    fn read_var_for_ssa(
        &mut self,
        block: usize,
        ty: Ty,
        preds: &[Vec<usize>],
        defs: &mut FxHashMap<usize, V>,
        visiting: &mut HashSet<usize>,
        created_phis: &mut Vec<u32>,
    ) -> V {
        if let Some(&v) = defs.get(&block) {
            return v;
        }
        let val = if preds[block].is_empty() {
            self.undef(ty)
        } else if preds[block].len() == 1 && !visiting.contains(&block) {
            visiting.insert(block);
            let v = self.read_var_for_ssa(preds[block][0], ty, preds, defs, visiting, created_phis);
            visiting.remove(&block);
            v
        } else {
            // Place a phi first to break CFG cycles.
            let phi = self.phi(block, ty);
            let V::Inst(phi_id) = phi else { unreachable!() };
            created_phis.push(phi_id);
            defs.insert(block, phi);
            let mut inc = Vec::with_capacity(preds[block].len());
            for &p in &preds[block] {
                let v = self.read_var_for_ssa(p, ty, preds, defs, visiting, created_phis);
                inc.push((v, p));
            }
            self.set_phi(phi, inc);
            phi
        };
        defs.insert(block, val);
        val
    }

    fn eliminate_trivial_phis(&mut self, rpo: &[usize], created_phis: &mut Vec<u32>) {
        if created_phis.is_empty() {
            return;
        }
        loop {
            let mut replace: FxHashMap<u32, V> = FxHashMap::default();
            let mut removed: HashSet<u32> = HashSet::new();
            for &pid in created_phis.iter() {
                let Op::Phi(ref inc) = self.insts[pid as usize].op else {
                    continue;
                };
                let mut unique: Option<V> = None;
                let mut trivial = true;
                for &(v, _) in inc {
                    if v == V::Inst(pid) {
                        continue;
                    }
                    match unique {
                        None => unique = Some(v),
                        Some(prev) if prev == v => {}
                        Some(_) => {
                            trivial = false;
                            break;
                        }
                    }
                }
                if trivial {
                    let sub = match unique {
                        Some(v) => v,
                        None => {
                            let ty = self.insts[pid as usize].ty;
                            self.undef(ty)
                        }
                    };
                    replace.insert(pid, sub);
                    removed.insert(pid);
                }
            }
            if removed.is_empty() {
                break;
            }
            // Flatten chained replacements.
            let keys: Vec<u32> = replace.keys().copied().collect();
            for k in keys {
                let mut v = replace[&k];
                let mut steps = 0;
                while let V::Inst(next) = v {
                    if let Some(&mapped) = replace.get(&next) {
                        if mapped == V::Inst(k) || steps > replace.len() {
                            break;
                        }
                        v = mapped;
                        steps += 1;
                    } else {
                        break;
                    }
                }
                replace.insert(k, v);
            }
            for &b in rpo {
                self.blocks[b].phis.retain(|id| !removed.contains(id));
                for &id in self.blocks[b].phis.iter().chain(self.blocks[b].body.iter()) {
                    map_operands(&mut self.insts[id as usize].op, |v| {
                        if let V::Inst(u) = *v {
                            if let Some(&sub) = replace.get(&u) {
                                *v = sub;
                            }
                        }
                    });
                }
                if let Some(Term::CondBr(V::Inst(u), t, f)) = self.blocks[b].term {
                    if let Some(&sub) = replace.get(&u) {
                        self.blocks[b].term = Some(Term::CondBr(sub, t, f));
                    }
                }
            }
            created_phis.retain(|id| !removed.contains(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::bitcode::{Bin, pred};

    /// Build a loop containing a side-entered join tail `join` with an escaping
    /// value read in the loop latch.
    fn build_loop_with_side_entered_tail(extra_inst: Option<(&str, Attr, i64)>) -> (Module, usize) {
        let mut m = Module::default();
        let i32t = m.int(32);
        let one = m.i32(1);
        let ten = m.i32(10);
        let zero = m.i32(0);

        let entry = m.new_block(); // 0
        let header = m.new_block(); // 1
        let branch = m.new_block(); // 2
        let then_b = m.new_block(); // 3
        let else_b = m.new_block(); // 4
        let join = m.new_block(); // 5 (side-entered from `branch` via `then_b` or `else_b`)
        let latch = m.new_block(); // 6
        let exit = m.new_block(); // 7

        m.terminate(entry, Term::Br(header));
        let iv = m.phi(header, i32t);
        let cond_hdr = m.cmp(header, pred::IULT, iv, ten);
        m.terminate(header, Term::CondBr(cond_hdr, branch, exit));

        let c_b = m.cmp(branch, pred::EQ, iv, zero);
        m.terminate(branch, Term::CondBr(c_b, then_b, else_b));

        // `then_b` either goes to `join` or skips straight to `latch`.
        let v_then = m.bin(then_b, Bin::Add, iv, one);
        let c_t = m.cmp(then_b, pred::IULT, v_then, ten);
        m.terminate(then_b, Term::CondBr(c_t, join, latch));

        // `else_b` goes straight to `join` (making `join` side-entered wrt `then_b`!).
        let v_else = m.bin(else_b, Bin::Add, iv, ten);
        m.terminate(else_b, Term::Br(join));

        // `join` merges `v_then` and `v_else`, optionally calls a restricted intrinsic.
        let jp = m.phi(join, i32t);
        m.set_phi(jp, vec![(v_then, then_b), (v_else, else_b)]);
        let jval = m.bin(join, Bin::Add, jp, one);
        if let Some((fname, attr, opcode)) = extra_inst {
            let fty = m.func_ty(i32t, vec![i32t]);
            let f = m.function(fname, fty, Some(attr), false);
            let op = m.i32(opcode as u32);
            let _ = m.call(join, f, vec![op]);
        }
        m.terminate(join, Term::Br(latch));

        // `latch` uses `jval` through a phi and loops back to `header`.
        let lp = m.phi(latch, i32t);
        m.set_phi(lp, vec![(v_then, then_b), (jval, join)]);
        let next = m.bin(latch, Bin::Add, lp, one);
        m.terminate(latch, Term::Br(header));
        m.set_phi(iv, vec![(zero, entry), (next, latch)]);

        m.terminate(exit, Term::Ret);
        (m, join)
    }

    #[test]
    fn duplicates_side_entered_loop_tail_and_preserves_ssa() {
        let (mut m, join) = build_loop_with_side_entered_tail(None);
        let count = m.duplicate_loop_tails();
        assert_eq!(count, 1, "expected side-entered join tail to be duplicated");
        // Original tail should be emptied with neutral `Ret` terminator.
        assert!(m.blocks[join].phis.is_empty());
        assert!(m.blocks[join].body.is_empty());
        assert!(matches!(m.blocks[join].term, Some(Term::Ret)));
        // Every reachable block still has a terminator.
        let (rpo, preds, _) = m.analyze();
        assert!(!rpo.contains(&join));
        for &b in &rpo {
            assert!(m.blocks[b].term.is_some());
            for &pid in &m.blocks[b].phis {
                let Op::Phi(ref inc) = m.insts[pid as usize].op else {
                    panic!("expected phi");
                };
                assert_eq!(inc.len(), preds[b].len(), "phi pred count mismatch in block {b}");
            }
        }
    }

    #[test]
    fn refuses_allocate_ray_query_and_no_duplicate_calls() {
        let (mut m_rq, _) =
            build_loop_with_side_entered_tail(Some(("dx.op.allocateRayQuery", Attr::NoUnwind, 178)));
        assert_eq!(m_rq.duplicate_loop_tails(), 0, "must not duplicate allocateRayQuery (178)");

        let (mut m_bar, _) =
            build_loop_with_side_entered_tail(Some(("dx.op.barrier", Attr::NoDuplicate, 80)));
        assert_eq!(m_bar.duplicate_loop_tails(), 0, "must not duplicate NoDuplicate barrier");
    }

    #[test]
    fn rolls_back_atomically_when_growth_budget_exceeded() {
        let (mut m, join) = build_loop_with_side_entered_tail(None);
        let i32t = m.int(32);
        let one = m.i32(1);
        // Replace `join`'s tiny body with many instructions so duplicating across
        // 2 preds exceeds +25% of the whole function.
        let last = m.blocks[join].phis[0];
        let last_v = V::Inst(last);
        let mut acc = last_v;
        for _ in 0..40 {
            let inst_v = m.bin(join, Bin::Add, acc, one);
            acc = inst_v;
        }
        // Re-route `join` to end cleanly with `acc` kept in latch phi.
        if let Op::Phi(ref mut inc) = m.insts[m.blocks[6].phis[0] as usize].op {
            inc[1].0 = acc;
        }
        let _ = i32t;
        // Move newly pushed body insts out of `join`'s end? They're already in `join`!
        let insts_before = m.insts.len();
        let blocks_before = m.blocks.len();
        let consts_before = m.consts.len();
        assert_eq!(m.duplicate_loop_tails(), 0, "growth cap should roll back cleanly");
        assert_eq!(m.insts.len(), insts_before);
        assert_eq!(m.blocks.len(), blocks_before);
        assert_eq!(m.consts.len(), consts_before);
        assert!(!m.blocks[join].body.is_empty());
    }

    #[test]
    fn bails_out_on_irreducible_cfg() {
        let mut m = Module::default();
        let i32t = m.int(32);
        let zero = m.i32(0);
        let entry = m.new_block(); // 0
        let a = m.new_block(); // 1
        let b = m.new_block(); // 2
        let exit = m.new_block(); // 3
        let c0 = m.cmp(entry, pred::EQ, zero, zero);
        m.terminate(entry, Term::CondBr(c0, a, b));
        let pa = m.phi(a, i32t);
        m.set_phi(pa, vec![(zero, entry), (zero, b)]);
        let ca = m.cmp(a, pred::EQ, pa, zero);
        m.terminate(a, Term::CondBr(ca, b, exit));
        let pb = m.phi(b, i32t);
        m.set_phi(pb, vec![(zero, entry), (zero, a)]);
        let cb = m.cmp(b, pred::EQ, pb, zero);
        m.terminate(b, Term::CondBr(cb, a, exit));
        m.terminate(exit, Term::Ret);
        assert_eq!(m.duplicate_loop_tails(), 0);
    }
}
