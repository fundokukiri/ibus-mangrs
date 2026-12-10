// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The state-B next-word ranking: interpolated Kneser-Ney over tier rows.
//!
//! Two tiers plus the global unigram stream. A candidate's score is
//! `(count - D(count)) / total + gamma * lower`, where `gamma` is the sum of the discounts of every row in that context
//! divided by the context total, and `lower` is the same expression one tier
//! down, ending at the unigram probability. A candidate the context does not
//! carry contributes `gamma * lower` only, which is what keeps a merely
//! frequent word from outranking a word the context actually predicts.
//!
//! Replaced stupid backoff (0.4 and 0.16 multipliers) on measured grounds: on
//! the shipped 100 MB model this interpolation lifted held-out two-word top-5
//! from 37.09 to 37.96 percent (+0.87) and top-3 by +0.63, while one-word
//! context moved less than 0.1. The discounts are estimated once at model
//! open from count-of-counts, never per keystroke.
//!
//! The pick-driven lift stays multiplicative — `1 + LIFT_PAIR*p + LIFT_FREQ*f`
//! on a candidate's final score (see `learn`) — because the tiers live in
//! probability space, where an additive count-space bonus would dwarf every
//! term.

/// One scored tier: the rows (id, count), their sum as the probability
/// denominator, and the per-count discounts D1, D2, D3+ for this order.
pub(crate) struct Tier<'a> {
    pub(crate) rows: &'a [(u32, u32)],
    pub(crate) total: f64,
    pub(crate) disc: [f64; 3],
}

/// The global unigram stream: row ids ordered count-desc then surface-asc
/// (positive counts only) and their counts.
pub(crate) struct UniStream<'a, C>
where
    C: Fn(u32) -> u32,
{
    pub(crate) order: &'a [u32],
    pub(crate) count: C,
    pub(crate) total: f64,
}

/// The discount a row gets, chosen by its own count bucket.
fn discount(count: u32, disc: &[f64; 3]) -> f64 {
    match count {
        1 => disc[0],
        2 => disc[1],
        _ => disc[2],
    }
}

/// Merge the tiers into the best `cap` candidates, best id first.
///
/// `surface_cmp` breaks score ties by name. The lift closure turns the pick
/// counts into a multiplicative bonus; it is deliberately not applied to
/// candidates that only reach the list through the unigram stream, whose
/// score carries no context meaning.
pub(crate) fn fused_state_b(
    ctx: Tier<'_>,
    backoff: Tier<'_>,
    uni: UniStream<'_, impl Fn(u32) -> u32>,
    surface_cmp: impl Fn(u32, u32) -> std::cmp::Ordering,
    lift: impl Fn(u32) -> f64,
    cap: usize,
) -> Vec<u32> {
    let ctx_total = ctx.total.max(1.0);
    let backoff_total = backoff.total.max(1.0);
    let uni_total = uni.total.max(1.0);
    let uni_p = |id: u32| (uni.count)(id) as f64 / uni_total;

    // gamma per tier: (sum of the discounts over its rows) / (its total).
    // One pass over the rows, no allocation.
    let backoff_has_rows = !backoff.rows.is_empty();
    let gamma_backoff = if backoff_has_rows {
        backoff
            .rows
            .iter()
            .map(|&(_, c)| discount(c, &backoff.disc))
            .sum::<f64>()
            / backoff_total
    } else {
        1.0
    };
    let gamma_ctx = if ctx.rows.is_empty() {
        1.0
    } else {
        ctx.rows
            .iter()
            .map(|&(_, c)| discount(c, &ctx.disc))
            .sum::<f64>()
            / ctx_total
    };

    let backoff_count: std::collections::HashMap<u32, u32> = backoff.rows.iter().copied().collect();

    // Probability carried by the tiers below the context tier.
    let lower_p = |id: u32| -> f64 {
        match backoff_count.get(&id) {
            Some(&c) if backoff_has_rows => {
                (c as f64 - discount(c, &backoff.disc)) / backoff_total + gamma_backoff * uni_p(id)
            }
            _ => gamma_backoff * uni_p(id),
        }
    };

    let mut in_ctx = std::collections::HashSet::new();
    // Kept sorted best-first by (score desc, surface asc); never longer
    // than `cap`. `consider` is the single entry point for every tier.
    let mut pool: Vec<(f64, u32)> = Vec::new();
    let consider = |pool: &mut Vec<(f64, u32)>, score: f64, id: u32| {
        if pool.len() == cap {
            let (worst_score, worst_id) = pool[cap - 1];
            let worse = worst_score
                .total_cmp(&score)
                .then_with(|| surface_cmp(worst_id, id));
            if worse != std::cmp::Ordering::Less {
                return; // the new candidate cannot displace the worst kept
            }
            pool.pop();
        } else if pool.len() > cap {
            return;
        }
        // An existing entry sorts before the new one when it is strictly
        // better: a higher score, or an equal score with a smaller surface.
        let pos = pool.partition_point(|&(s, i)| {
            s.total_cmp(&score) == std::cmp::Ordering::Greater
                || (s.total_cmp(&score) == std::cmp::Ordering::Equal
                    && surface_cmp(i, id) == std::cmp::Ordering::Less)
        });
        pool.insert(pos, (score, id));
        if pool.len() > cap {
            pool.pop();
        }
    };

    // The context tier competes whole — the engine serves `cap` slots, so
    // unlike the evaluator's top-5 stream no row may be dropped for
    // ranking past the seed (it would vanish from ranks 6..cap).
    for &(id, count) in ctx.rows {
        in_ctx.insert(id);
        let own = (count as f64 - discount(count, &ctx.disc)) / ctx_total;
        consider(&mut pool, (own + gamma_ctx * lower_p(id)) * lift(id), id);
    }
    // Candidates the context does not carry ride the backoff tiers, scaled
    // by the context's own backoff weight.
    for &(id, _) in backoff.rows {
        if in_ctx.contains(&id) {
            continue;
        }
        consider(&mut pool, gamma_ctx * lower_p(id) * lift(id), id);
    }
    // The unigram stream only descends (count order), so once it falls
    // below the kept worst, every later row loses too. Ties at the worst
    // keep walking: within one count the stream orders surfaces ascending,
    // but the kept worst may sit in a different count group.
    for &id in uni.order {
        if in_ctx.contains(&id) || backoff_count.contains_key(&id) {
            continue;
        }
        let score = gamma_ctx * gamma_backoff * uni_p(id);
        if pool.len() == cap {
            let (worst_score, _) = pool[cap - 1];
            if score < worst_score {
                break;
            }
        }
        consider(&mut pool, score, id);
    }
    pool.into_iter().map(|(_, id)| id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic vocabulary: stable ids with stable names, so the tie-break
    // and the expected orders read directly.
    const X: u32 = 0;
    const Y: u32 = 1;
    const Z: u32 = 2;
    const U: u32 = 3;
    const V: u32 = 4;
    const W: u32 = 5;
    fn name(id: u32) -> &'static str {
        match id {
            X => "x",
            Y => "y",
            Z => "z",
            U => "u",
            V => "v",
            W => "w",
            _ => "?",
        }
    }
    fn cmp(x: u32, y: u32) -> std::cmp::Ordering {
        name(x).cmp(name(y))
    }
    fn tier(rows: &[(u32, u32)], total: f64, disc: [f64; 3]) -> Tier<'_> {
        Tier { rows, total, disc }
    }
    /// Faulty-model discounts: a fixed 0.5 everywhere keeps the hand
    /// arithmetic readable.
    const HALF: [f64; 3] = [0.5, 0.5, 0.5];
    /// No discounting turns interpolation back into plain relative
    /// frequency, which pins the lift, cap and tie-break behaviour.
    const NONE: [f64; 3] = [0.0, 0.0, 0.0];
    fn uni(order: &'static [u32], total: f64) -> UniStream<'static, impl Fn(u32) -> u32> {
        UniStream {
            order,
            count: |id| match id {
                U => 100,
                V => 50,
                W => 10,
                _ => 0,
            },
            total,
        }
    }

    #[test]
    fn interpolation_mixes_the_lower_tiers_into_every_candidate() {
        // ctx y=6 x=4 of 10, backoff z=9 x=9 of 18, unigram u=100 v=50 w=10
        // of 1000, D=0.5 everywhere:
        //   gamma_ctx = 1.0/10 = 0.1, gamma_backoff = 1.0/18 = 0.0556
        //   p_back(x) = 8.5/18 = 0.4722 (x carries no unigram count)
        //   p_ctx(y)  = 5.5/10 = 0.55
        //   p_ctx(x)  = 3.5/10 + 0.1*0.4722 = 0.3972
        //   p_ctx(z)  = 0 + 0.1*0.4722 = 0.0472
        let ctx_rows = [(Y, 6), (X, 4)];
        let backoff_rows = [(Z, 9), (X, 9)];
        let out = fused_state_b(
            tier(&ctx_rows, 10.0, HALF),
            tier(&backoff_rows, 18.0, HALF),
            uni(&[U, V, W], 1000.0),
            cmp,
            |_| 1.0,
            25,
        );
        assert_eq!(out, vec![Y, X, Z, U, V, W]);
    }

    #[test]
    fn a_context_word_beats_a_much_more_frequent_backoff_word() {
        // The failure this rewrite exists for: z is seen 1000 times after the
        // last word, y twice after the pair. Under the old 0.4 tier
        // multiplier z won and the strip suggested the wrong word. The
        // discounts are the fallback both shipped models run under (their
        // n-gram sections carry no count-1 rows), and count 2 is where the
        // context word starts winning: the next test pins the other side.
        let ctx_rows = [(Y, 2)];
        let backoff_rows = [(Z, 1000)];
        let out = fused_state_b(
            tier(&ctx_rows, 2.0, crate::predict::DISCOUNT_FALLBACK),
            tier(&backoff_rows, 1000.0, crate::predict::DISCOUNT_FALLBACK),
            uni(&[], 1.0),
            cmp,
            |_| 1.0,
            5,
        );
        assert_eq!(out.first(), Some(&Y), "the context word leads");
    }

    #[test]
    fn a_count_one_context_row_still_loses_to_a_frequent_backoff_word() {
        // The boundary above: with D1 0.75 a count-1 context row keeps only
        // a quarter of the mass and gamma 0.75 hands the frequent word
        // nearly all of it. No shipped model can produce such a row; a
        // model packed with trigram_min = 1 would.
        let ctx_rows = [(Y, 1)];
        let backoff_rows = [(Z, 1000)];
        let out = fused_state_b(
            tier(&ctx_rows, 1.0, crate::predict::DISCOUNT_FALLBACK),
            tier(&backoff_rows, 1000.0, crate::predict::DISCOUNT_FALLBACK),
            uni(&[], 1.0),
            cmp,
            |_| 1.0,
            5,
        );
        assert_eq!(out.first(), Some(&Z), "the frequent backoff word wins");
    }

    #[test]
    fn a_model_with_estimated_bigram_discounts_still_keeps_the_context_word() {
        // The third model generation packs the bigram section with count-1
        // rows, so the bigram order estimates its discounts from the file
        // (D1/D2/D3+ = 0.698/1.209/1.023) instead of the fallback. The
        // context tier stays on the trigram fallback, and a minimum-count
        // trigram row keeps the top over the most frequent bigram word.
        let v3_bigram: [f64; 3] = [0.698, 1.209, 1.023];
        let ctx_rows = [(Y, 3)];
        let backoff_rows = [(Z, 1000)];
        let out = fused_state_b(
            tier(&ctx_rows, 3.0, crate::predict::DISCOUNT_FALLBACK),
            tier(&backoff_rows, 1000.0, v3_bigram),
            uni(&[], 1.0),
            cmp,
            |_| 1.0,
            5,
        );
        assert_eq!(out.first(), Some(&Y), "the context word leads");
    }

    #[test]
    fn a_picked_candidate_is_lifted_by_the_bonus() {
        // No discounting: y = 0.6, x = 0.4 * 3 = 1.2.
        let ctx_rows = [(Y, 6), (X, 4)];
        let out = fused_state_b(
            tier(&ctx_rows, 10.0, NONE),
            tier(&[], 1.0, NONE),
            uni(&[], 1000.0),
            cmp,
            |id| if id == X { 3.0 } else { 1.0 },
            25,
        );
        assert_eq!(out, vec![X, Y]);
    }

    #[test]
    fn caps_and_keeps_the_best() {
        // Eight same-shape candidates over a cap of 3: the top three by
        // count survive, nothing else leaks in.
        let rows: Vec<(u32, u32)> = (0..8).map(|i| (i, 8 - i)).collect();
        let out = fused_state_b(
            tier(&rows, 36.0, NONE),
            tier(&[], 1.0, NONE),
            uni(&[], 1000.0),
            cmp,
            |_| 1.0,
            3,
        );
        assert_eq!(out, vec![0, 1, 2]);
    }

    #[test]
    fn ties_break_by_surface() {
        // Equal counts across two candidates: the smaller surface leads.
        let rows = [(W, 5), (V, 5)];
        let out = fused_state_b(
            tier(&rows, 10.0, NONE),
            tier(&[], 1.0, NONE),
            uni(&[], 1000.0),
            cmp,
            |_| 1.0,
            25,
        );
        assert_eq!(out, vec![V, W]);
    }

    #[test]
    fn an_empty_context_still_answers_from_the_backoff_tiers() {
        // One-token shape: the context tier is empty, so every candidate
        // comes from the bigram rows and the unigram fill.
        let backoff_rows = [(Z, 3), (Y, 1)];
        let out = fused_state_b(
            tier(&[], 1.0, NONE),
            tier(&backoff_rows, 4.0, NONE),
            uni(&[U], 1000.0),
            cmp,
            |_| 1.0,
            25,
        );
        assert_eq!(out, vec![Z, Y, U]);
    }

    #[test]
    fn discount_zero_matches_relative_frequency() {
        // Guards the arithmetic above: with no discounts and no backoff the
        // ranking is exactly count order.
        let rows = [(Y, 3), (X, 1), (Z, 2)];
        let out = fused_state_b(
            tier(&rows, 6.0, NONE),
            tier(&[], 1.0, NONE),
            uni(&[], 1.0),
            cmp,
            |_| 1.0,
            25,
        );
        assert_eq!(out, vec![Y, Z, X]);
    }
}
