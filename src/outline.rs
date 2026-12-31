//! Outline document representation, skeleton layout, `cgs::answer::read` model parsing,
//! Markdown rendering, and `part` mark construction.

use std::collections::{BTreeMap, BTreeSet};

use cgs::CONTRACT;
use cgs::answer::{self, AnswerFault};
use cgs::kit::{Fault, Finding};
use cgs::noun::{Mark, MarkKind, MarkPosition};
use cgs::reason::Cause;
use cgs::{Refusal, Result};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::brief::{
    Brief, FlowKind, OutlineDraft, OutlinePartDraft, OutlineSizedWordsAnswer, OutlineWordsAnswer,
    SizeSpec, WrittenOutline,
};
use crate::style::{EffectivePlan, Presence, ResolvedPartSpec};

/// Link to a `story.arc` work or input incorporated into this outline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoryLink {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<String>,
}

/// One part in the finished `outline.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutlinePart {
    pub id: String,
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    pub level: u32,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// Canonical JSON outline output (`role: "outline"`, `application/json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutlineDoc {
    pub contract: u16,
    pub title: String,
    pub summary: String,
    pub aim: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progression: Option<String>,
    pub flow: FlowKind,
    pub unit: String,
    pub total_size: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub character: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story: Option<StoryLink>,
    pub parts: Vec<OutlinePart>,
}

/// Summarized `story.arc` context extracted from a contracted part or `story` input.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoryContext {
    pub work: Option<String>,
    pub version: Option<u32>,
    pub beats: Vec<String>,
    pub summary_lines: Vec<String>,
}

/// Computes spine total size from parts (level 1 parts when any exist; under branching,
/// level 2+ drill-downs budget separately off-spine).
pub fn spine_total(parts: &[OutlinePart]) -> u64 {
    let has_top = parts.iter().any(|p| p.level == 1);
    if has_top {
        parts
            .iter()
            .filter(|p| p.level == 1)
            .fold(0u64, |acc, p| acc.saturating_add(p.size))
    } else {
        parts.iter().fold(0u64, |acc, p| acc.saturating_add(p.size))
    }
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

/// Fixed or unbudgeted size state of a laid-out skeleton.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkeletonMode {
    /// Code laid out every part's exact size and share; model fills words only.
    WordsOnly,
    /// Code laid out parts, roles, modes, levels, transitions, and presence,
    /// but sizes were not specified in `cds` or `brief`; model fills words and sizes.
    WordsAndSizes,
}

/// One part laid out in code from `cdso` and `brief.parts`.
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonPart {
    pub id: String,
    pub slot: Option<String>,
    pub template_about: String,
    pub brief_about: Option<String>,
    pub role: Option<String>,
    pub mode: Option<String>,
    pub level: u32,
    pub size: Option<u64>,
    pub hint_size: Option<SizeSpec>,
    pub part_size: Option<[u64; 2]>,
    pub share: Option<f64>,
    pub share_range: Option<[f64; 2]>,
    pub transition: Option<String>,
    pub presence: Option<String>,
    pub beats: Vec<String>,
}

/// Structural skeleton laid out by code from `cdso` and `brief`.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineSkeleton {
    pub mode: SkeletonMode,
    pub total_size: Option<u64>,
    pub has_unmapped_brief_parts: bool,
    pub parts: Vec<SkeletonPart>,
}

impl OutlineSkeleton {
    /// True when code has laid out every size and the brief already carries the words for every
    /// part, so no model call is needed.
    pub fn is_complete_without_model(&self) -> bool {
        self.mode == SkeletonMode::WordsOnly
            && !self.parts.is_empty()
            && self.parts.iter().all(|p| p.brief_about.is_some())
    }
}

/// Result of reading raw model output bytes against the active form and skeleton.
pub enum ModelParseOutcome {
    Draft(OutlineDraft),
    Faults(Vec<Fault>),
}

fn has_cds_skeleton(plan: &EffectivePlan) -> bool {
    plan.resolved.parts.iter().any(|p| {
        p.level_explicit
            || p.mode.is_some()
            || p.role.is_some()
            || p.part_size.is_some()
            || p.share.is_some()
            || p.presence_explicit
            || p.transition.is_some()
    })
}

fn match_brief_hint_to_spec<'a>(
    hint_id: &str,
    hint_role: Option<&str>,
    specs: &'a [ResolvedPartSpec],
) -> Option<&'a ResolvedPartSpec> {
    if let Some(exact) = specs.iter().find(|s| s.id == hint_id) {
        return Some(exact);
    }
    specs.iter().find(|s| {
        matches!(s.presence, Presence::OneOrMore | Presence::ZeroOrMore)
            && (hint_id.starts_with(&format!("{}-", s.id))
                || hint_role.is_some_and(|r| s.role.as_deref() == Some(r)))
    })
}

fn part_from_spec(
    spec: &ResolvedPartSpec,
    id: String,
    slot: Option<String>,
    hint: Option<&crate::brief::BriefPartHint>,
) -> SkeletonPart {
    SkeletonPart {
        id,
        slot,
        template_about: spec.about.clone(),
        brief_about: hint.map(|h| h.about.clone()),
        role: hint
            .and_then(|h| h.role.clone())
            .or_else(|| spec.role.clone()),
        mode: hint
            .and_then(|h| h.mode.clone())
            .or_else(|| spec.mode.clone()),
        level: hint.and_then(|h| h.level).unwrap_or(spec.level),
        size: None,
        hint_size: hint.and_then(|h| h.size),
        part_size: spec.part_size,
        share: None,
        share_range: spec.share,
        transition: spec.transition.clone(),
        presence: spec
            .presence_explicit
            .then(|| spec.presence.as_str().to_owned()),
        beats: hint.map(|h| h.beats.clone()).unwrap_or_default(),
    }
}

fn apply_boundary_transitions(parts: &mut [SkeletonPart], flow: FlowKind) {
    let len = parts.len();
    for idx in 0..len {
        let is_final = idx + 1 == len;
        let is_branch_end = flow == FlowKind::Branching
            && parts[idx].level >= 2
            && parts
                .get(idx + 1)
                .is_some_and(|n| n.level < parts[idx].level);
        if flow == FlowKind::RandomAccess || is_final || is_branch_end {
            parts[idx].transition = None;
        }
    }
}

fn share_bounds_for_total(
    range: [f64; 2],
    total: u64,
    lo_cap: u64,
    hi_cap: u64,
) -> Option<(u64, u64)> {
    let t = total as f64;
    let mut lo = lo_cap.max((((range[0] - 0.05).max(0.0) * t) / 100.0).ceil() as u64);
    let mut hi = hi_cap.min((((range[1] + 0.05).min(100.0) * t) / 100.0).floor() as u64);
    while lo <= hi && (lo as f64 / t) * 100.0 + 0.05 < range[0] {
        lo += 1;
    }
    while lo <= hi && (hi as f64 / t) * 100.0 - 0.05 > range[1] {
        hi = hi.checked_sub(1)?;
    }
    (lo <= hi).then_some((lo, hi))
}

fn distribute_step(
    weights: &mut [u64],
    bounds: &[(u64, u64)],
    sum: &mut u128,
    limit: u128,
    grow: bool,
) -> bool {
    let gap = if grow { limit - *sum } else { *sum - limit };
    let active = weights
        .iter()
        .enumerate()
        .filter(|&(k, &w)| {
            if grow {
                w < bounds[k].1
            } else {
                w > bounds[k].0
            }
        })
        .count() as u128;
    if active == 0 {
        return false;
    }
    let base = (gap / active).max(1);
    let mut rem = if gap >= active { gap % active } else { 0 };
    for (k, w) in weights.iter_mut().enumerate() {
        let slack = u128::from(if grow {
            bounds[k].1 - *w
        } else {
            *w - bounds[k].0
        });
        if slack == 0 {
            continue;
        }
        let need = if grow { limit - *sum } else { *sum - limit };
        let step = (base + u128::from(rem > 0)).min(slack).min(need);
        if step == 0 {
            break;
        }
        if grow {
            *w += step as u64;
            *sum += step;
        } else {
            *w -= step as u64;
            *sum -= step;
        }
        if step > base && rem > 0 {
            rem -= 1;
        }
        if *sum == limit {
            break;
        }
    }
    true
}

fn adjust_weights(
    weights: &mut [u64],
    bounds: &[(u64, u64)],
    limit: u64,
    allow_below: bool,
) -> bool {
    let mut sum: u128 = weights.iter().map(|&w| u128::from(w)).sum();
    let limit128 = u128::from(limit);
    while !allow_below && sum < limit128 {
        if !distribute_step(weights, bounds, &mut sum, limit128, true) {
            return false;
        }
    }
    while sum > limit128 {
        if !distribute_step(weights, bounds, &mut sum, limit128, false) {
            return false;
        }
    }
    true
}

/// Allocates budgets across `indices` within `budget` (`exact == true` for spine, `false` for
/// linear children), pooling `share_range` by slot key (`slot.unwrap_or(id)`) before splitting
/// across repeated instances of the same slot.
fn allocate_pooled_group(
    parts: &[SkeletonPart],
    indices: &[usize],
    base_bounds: &[(u64, u64)],
    budget: u64,
    exact: bool,
) -> Option<Vec<u64>> {
    if indices.is_empty() {
        return Some(Vec::new());
    }
    let mut group_order: Vec<&str> = Vec::new();
    let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (k, &idx) in indices.iter().enumerate() {
        let key = parts[idx].slot.as_deref().unwrap_or(parts[idx].id.as_str());
        if !groups.contains_key(key) {
            group_order.push(key);
        }
        groups.entry(key).or_default().push(k);
    }

    let mut g_bounds = Vec::with_capacity(group_order.len());
    let mut g_weights = Vec::with_capacity(group_order.len());
    for &key in &group_order {
        let members = &groups[key];
        let g_base_lo = members
            .iter()
            .fold(0u64, |acc, &k| acc.saturating_add(base_bounds[k].0));
        let g_base_hi = members
            .iter()
            .fold(0u64, |acc, &k| acc.saturating_add(base_bounds[k].1));
        let sr = parts[indices[members[0]]].share_range;
        let (g_lo, g_hi) = if let Some(sr) = sr {
            if budget == 0 {
                return None;
            }
            share_bounds_for_total(sr, budget, g_base_lo, g_base_hi.min(budget))?
        } else {
            (g_base_lo, g_base_hi.min(budget))
        };
        if g_lo > g_hi {
            return None;
        }
        let all_hinted = members
            .iter()
            .all(|&k| parts[indices[k]].hint_size.is_some());
        let g_target = if all_hinted {
            members.iter().fold(0u64, |acc, &k| {
                let [a, b] = parts[indices[k]].hint_size.expect("all_hinted").as_range();
                acc.saturating_add(a + (b - a) / 2)
            })
        } else if let Some(sr) = sr {
            (((sr[0] + sr[1]) / 2.0) * budget as f64 / 100.0).round() as u64
        } else if g_hi < budget {
            g_lo + (g_hi - g_lo) / 2
        } else {
            budget / group_order.len() as u64
        };
        g_bounds.push((g_lo, g_hi));
        g_weights.push(g_target.clamp(g_lo, g_hi));
    }

    let sum_g_lo = g_bounds.iter().fold(0u64, |a, &(l, _)| a.saturating_add(l));
    let sum_g_hi = g_bounds.iter().fold(0u64, |a, &(_, h)| a.saturating_add(h));
    if sum_g_lo > budget || (exact && budget > sum_g_hi) {
        return None;
    }
    if !adjust_weights(&mut g_weights, &g_bounds, budget, !exact) {
        return None;
    }

    let mut out = vec![0u64; indices.len()];
    for (g_idx, &key) in group_order.iter().enumerate() {
        let members = &groups[key];
        let g_budget = g_weights[g_idx];
        let mut m_bounds = Vec::with_capacity(members.len());
        let mut m_weights = Vec::with_capacity(members.len());
        for &k in members {
            let (lo, hi) = (base_bounds[k].0, base_bounds[k].1.min(g_budget));
            if lo > hi {
                return None;
            }
            let target = if let Some(sz) = parts[indices[k]].hint_size {
                let [a, b] = sz.as_range();
                a + (b - a) / 2
            } else if hi < g_budget {
                lo + (hi - lo) / 2
            } else {
                g_budget / members.len() as u64
            };
            m_bounds.push((lo, hi));
            m_weights.push(target.clamp(lo, hi));
        }
        if !adjust_weights(&mut m_weights, &m_bounds, g_budget, false) {
            return None;
        }
        for (&k, w) in members.iter().zip(m_weights) {
            out[k] = w;
        }
    }
    Some(out)
}

fn search_spine_total(
    parts: &[SkeletonPart],
    spine_indices: &[usize],
    base_bounds: &[(u64, u64)],
    bounds: (u64, u64, u64, u64),
) -> Option<(u64, Vec<u64>)> {
    let (anchor, lo_t, hi_t, max_delta) = bounds;
    for delta in 0..=max_delta {
        for cand in [anchor.saturating_add(delta), anchor.saturating_sub(delta)] {
            if cand >= lo_t
                && cand <= hi_t
                && cand > 0
                && let Some(w) =
                    allocate_pooled_group(parts, spine_indices, base_bounds, cand, true)
            {
                return Some((cand, w));
            }
        }
    }
    for cand in [lo_t, hi_t] {
        if cand > 0
            && let Some(w) = allocate_pooled_group(parts, spine_indices, base_bounds, cand, true)
        {
            return Some((cand, w));
        }
    }
    None
}

fn solve_skeleton_sizes(parts: &mut [SkeletonPart], plan: &EffectivePlan) -> Option<u64> {
    if parts.is_empty() {
        return None;
    }
    let has_level_1 = parts.iter().any(|p| p.level == 1);
    let spine_indices: Vec<usize> = parts
        .iter()
        .enumerate()
        .filter(|(_, p)| !has_level_1 || p.level == 1)
        .map(|(i, _)| i)
        .collect();
    if spine_indices.is_empty() {
        return None;
    }
    let spine_sized = spine_indices
        .iter()
        .all(|&i| parts[i].hint_size.is_some() || parts[i].part_size.is_some());
    let spine_budgeted = plan.size.is_some()
        && (spine_indices.len() == 1
            || spine_indices.iter().all(|&i| {
                parts[i].hint_size.is_some()
                    || parts[i].part_size.is_some()
                    || parts[i].share_range.is_some()
            }));
    if !spine_sized && !spine_budgeted {
        return None;
    }
    for p in parts.iter() {
        if p.level < 2 {
            continue;
        }
        let has_own = p.hint_size.is_some() || p.part_size.is_some();
        let ok = match plan.flow {
            FlowKind::Branching => has_own,
            FlowKind::Linear | FlowKind::RandomAccess => has_own || p.share_range.is_some(),
        };
        if !ok {
            return None;
        }
    }

    let mut base_bounds = Vec::with_capacity(spine_indices.len());
    for &i in &spine_indices {
        let (lo, hi) = match (
            parts[i].hint_size.map(SizeSpec::as_range),
            parts[i].part_size,
        ) {
            (Some([a, b]), Some([c, d])) => (a.max(c), b.min(d)),
            (Some([a, b]), None) | (None, Some([a, b])) => (a, b),
            (None, None) => {
                let min_v = if parts[i].share_range == Some([0.0, 0.0]) {
                    0
                } else {
                    1
                };
                (min_v, u64::MAX)
            }
        };
        if lo > hi {
            return None;
        }
        base_bounds.push((lo, hi));
    }

    let sum_lo = base_bounds
        .iter()
        .fold(0u64, |a, &(l, _)| a.saturating_add(l));
    let sum_hi = base_bounds
        .iter()
        .fold(0u64, |a, &(_, h)| a.saturating_add(h));

    let (total, spine_weights) = if let Some([t_min, t_max]) = plan.size {
        let lo_t = t_min.max(sum_lo).max(1);
        let hi_t = t_max.min(sum_hi);
        if lo_t > hi_t {
            return None;
        }
        let mid = lo_t + (hi_t - lo_t) / 2;
        search_spine_total(parts, &spine_indices, &base_bounds, (mid, lo_t, hi_t, 256))?
    } else {
        let mid_sum = base_bounds
            .iter()
            .map(|&(l, h)| u128::from(l + (h - l) / 2))
            .sum::<u128>()
            .clamp(1, u128::from(u64::MAX)) as u64;
        let lo_t = sum_lo.max(1);
        search_spine_total(
            parts,
            &spine_indices,
            &base_bounds,
            (mid_sum, lo_t, sum_hi, 64),
        )?
    };

    for (k, &idx) in spine_indices.iter().enumerate() {
        let w = spine_weights[k];
        parts[idx].size = Some(w);
        parts[idx].share = Some(round2((w as f64 / total as f64) * 100.0));
    }

    // Solve level >= 2 nested or branching drill-down parts.
    if plan.flow == FlowKind::Branching {
        for p in parts.iter_mut() {
            if p.level < 2 {
                continue;
            }
            let (lo, hi) = match (p.hint_size.map(SizeSpec::as_range), p.part_size) {
                (Some([a, b]), Some([c, d])) => (a.max(c), b.min(d)),
                (Some([a, b]), None) | (None, Some([a, b])) => (a, b),
                (None, None) => return None,
            };
            if lo > hi {
                return None;
            }
            p.size = Some(lo + (hi - lo) / 2);
            p.share = Some(0.0);
        }
    } else {
        for p_idx in 0..parts.len() {
            let parent_level = parts[p_idx].level;
            let parent_size = parts[p_idx].size?;
            let child_level = parent_level.saturating_add(1);
            let mut child_indices = Vec::new();
            for (c_idx, child) in parts.iter().enumerate().skip(p_idx + 1) {
                if child.level <= parent_level {
                    break;
                }
                if child.level == child_level {
                    child_indices.push(c_idx);
                }
            }
            if child_indices.is_empty() {
                continue;
            }
            let mut c_bounds = Vec::with_capacity(child_indices.len());
            for &c_idx in &child_indices {
                let (lo, mut hi) = match (
                    parts[c_idx].hint_size.map(SizeSpec::as_range),
                    parts[c_idx].part_size,
                ) {
                    (Some([a, b]), Some([c, d])) => (a.max(c), b.min(d)),
                    (Some([a, b]), None) | (None, Some([a, b])) => (a, b),
                    (None, None) => (0, parent_size),
                };
                hi = hi.min(parent_size);
                if lo > hi {
                    return None;
                }
                c_bounds.push((lo, hi));
            }
            let c_weights =
                allocate_pooled_group(parts, &child_indices, &c_bounds, parent_size, false)?;
            for (k, &c_idx) in child_indices.iter().enumerate() {
                let w = c_weights[k];
                parts[c_idx].size = Some(w);
                parts[c_idx].share =
                    (parent_size > 0).then(|| round2((w as f64 / parent_size as f64) * 100.0));
            }
        }
    }

    Some(total)
}

/// Lays out the structural skeleton in code from `cdso` and `brief.parts`. Returns `None` when
/// `cdso` defines no part skeleton.
pub fn lay_out_skeleton(plan: &EffectivePlan, brief: &Brief) -> Option<OutlineSkeleton> {
    if !has_cds_skeleton(plan) {
        return None;
    }

    let specs = &plan.resolved.parts;
    let mapped_hints: Vec<Option<&ResolvedPartSpec>> = brief
        .parts
        .iter()
        .map(|h| match_brief_hint_to_spec(&h.id, h.role.as_deref(), specs))
        .collect();

    let min_ps_of = |spec: &ResolvedPartSpec| -> u64 {
        spec.part_size.map_or_else(
            || if spec.share == Some([0.0, 0.0]) { 0 } else { 1 },
            |r| r[0],
        )
    };
    let mut used_min_spine = specs
        .iter()
        .filter(|s| s.level == 1 && matches!(s.presence, Presence::Required | Presence::OneOrMore))
        .map(min_ps_of)
        .fold(0u64, u64::saturating_add);
    let mut used_min_share: f64 = specs
        .iter()
        .filter(|s| s.level == 1 && matches!(s.presence, Presence::Required | Presence::OneOrMore))
        .filter_map(|s| s.share.map(|r| r[0]))
        .sum();

    let mut parts: Vec<SkeletonPart> = Vec::new();
    let mut omitted_below_level: Option<u32> = None;

    for spec in specs {
        if let Some(om_lvl) = omitted_below_level {
            if spec.level > om_lvl {
                continue;
            }
            omitted_below_level = None;
        }
        let matching: Vec<_> = brief
            .parts
            .iter()
            .zip(mapped_hints.iter())
            .filter(|(_, m)| m.is_some_and(|s| s.id == spec.id))
            .map(|(h, _)| h)
            .collect();

        if matching.is_empty() {
            let opt_min_ps = min_ps_of(spec);
            let opt_min_sh = spec.share.map_or(0.0, |r| r[0]);
            let include = match spec.presence {
                Presence::Required | Presence::OneOrMore => true,
                Presence::Optional if !brief.parts.is_empty() => false,
                Presence::Optional => {
                    let branching_unsized = plan.flow == FlowKind::Branching
                        && spec.level >= 2
                        && spec.part_size.is_none();
                    let exceeds_total = plan.size.is_some_and(|[_, mx]| {
                        spec.level == 1 && used_min_spine.saturating_add(opt_min_ps) > mx
                    });
                    let exceeds_share =
                        spec.level == 1 && used_min_share + opt_min_sh > 100.0 + 0.05;
                    !branching_unsized && !exceeds_total && !exceeds_share
                }
                Presence::ZeroOrMore => false,
            };
            if !include {
                omitted_below_level = Some(spec.level);
                continue;
            }
            if spec.presence == Presence::Optional && spec.level == 1 {
                used_min_spine = used_min_spine.saturating_add(opt_min_ps);
                used_min_share += opt_min_sh;
            }
            parts.push(part_from_spec(spec, spec.id.clone(), None, None));
        } else {
            if spec.presence == Presence::Optional && spec.level == 1 {
                used_min_spine = used_min_spine.saturating_add(min_ps_of(spec));
                used_min_share += spec.share.map_or(0.0, |r| r[0]);
            }
            for h in matching {
                let slot = (h.id != spec.id).then(|| spec.id.clone());
                parts.push(part_from_spec(spec, h.id.clone(), slot, Some(h)));
            }
        }
    }

    // If total_min exceeds the sum of spine max part-sizes and a repeatable spine slot has
    // positive max part-size, insert repeated instances at that slot's position in the outline.
    if let Some([t_min, _]) = plan.size {
        let max_sum: u64 = parts
            .iter()
            .filter(|p| p.level == 1)
            .map(|p| p.part_size.map_or(u64::MAX, |r| r[1]))
            .fold(0u64, u64::saturating_add);
        if max_sum < t_min
            && let Some((rep_idx, rep_spec)) = specs.iter().enumerate().rfind(|(_, s)| {
                s.level == 1
                    && matches!(s.presence, Presence::OneOrMore | Presence::ZeroOrMore)
                    && s.part_size.is_none_or(|r| r[1] > 0)
            })
        {
            let mut insert_at = parts
                .iter()
                .rposition(|p| {
                    p.slot.as_deref() == Some(rep_spec.id.as_str()) || p.id == rep_spec.id
                })
                .map(|pos| pos + 1)
                .unwrap_or_else(|| {
                    specs[rep_idx + 1..]
                        .iter()
                        .find_map(|later| {
                            parts.iter().position(|p| {
                                p.slot.as_deref() == Some(later.id.as_str()) || p.id == later.id
                            })
                        })
                        .unwrap_or(parts.len())
                });
            let mut rem = t_min - max_sum;
            let step_max = rep_spec.part_size.map_or(t_min, |r| r[1]).max(1);
            let mut seq = 1usize;
            while rem > 0 {
                let mut id = format!("{}-{seq}", rep_spec.id);
                while parts.iter().any(|p| p.id == id) {
                    seq += 1;
                    id = format!("{}-{seq}", rep_spec.id);
                }
                parts.insert(
                    insert_at,
                    part_from_spec(rep_spec, id, Some(rep_spec.id.clone()), None),
                );
                insert_at += 1;
                rem = rem.saturating_sub(step_max);
                seq += 1;
            }
        }
    }

    let mut has_unmapped_brief_parts = false;
    for (h, mapped) in brief.parts.iter().zip(mapped_hints.iter()) {
        if mapped.is_none() {
            has_unmapped_brief_parts = true;
            parts.push(SkeletonPart {
                id: h.id.clone(),
                slot: None,
                template_about: h.about.clone(),
                brief_about: Some(h.about.clone()),
                role: h.role.clone(),
                mode: h.mode.clone(),
                level: h.level.unwrap_or(1),
                size: None,
                hint_size: h.size,
                part_size: h.size.map(SizeSpec::as_range),
                share: None,
                share_range: None,
                transition: None,
                presence: None,
                beats: h.beats.clone(),
            });
        }
    }

    if parts.is_empty() {
        return None;
    }

    apply_boundary_transitions(&mut parts, plan.flow);
    let total = solve_skeleton_sizes(&mut parts, plan);
    let mode = if total.is_some() {
        SkeletonMode::WordsOnly
    } else {
        SkeletonMode::WordsAndSizes
    };
    Some(OutlineSkeleton {
        mode,
        total_size: total,
        has_unmapped_brief_parts,
        parts,
    })
}

/// Builds an `OutlineDraft` directly when a skeleton has fixed sizes and `brief.parts` supplied
/// every part's words.
pub fn skeleton_direct_draft(skeleton: &OutlineSkeleton, brief: &Brief) -> OutlineDraft {
    OutlineDraft {
        title: brief.title.clone().unwrap_or_else(|| brief.topic.clone()),
        summary: brief.goal.clone(),
        aim: None,
        progression: None,
        flow: None,
        unit: None,
        parts: skeleton
            .parts
            .iter()
            .map(|sp| OutlinePartDraft {
                id: sp.id.clone(),
                about: sp
                    .brief_about
                    .clone()
                    .unwrap_or_else(|| sp.template_about.clone()),
                role: sp.role.clone(),
                mode: sp.mode.clone(),
                level: Some(sp.level),
                size: sp.size.unwrap_or(0),
                share: sp.share,
                transition: sp.transition.clone(),
                presence: sp.presence.clone(),
                slot: sp.slot.clone(),
                beats: sp.beats.clone(),
                notes: Vec::new(),
            })
            .collect(),
    }
}

fn faults_from_answer(fault: AnswerFault) -> Vec<Fault> {
    match fault.reason() {
        Finding::Faults(fs) => fs,
        _ => Vec::new(),
    }
}

struct ModelPartEntry {
    id: String,
    about: String,
    size: Option<u64>,
    beats: Vec<String>,
    notes: Vec<String>,
}

fn merge_skeleton_parts(
    skeleton: &OutlineSkeleton,
    title: String,
    summary: Option<String>,
    ans_parts: Vec<ModelPartEntry>,
) -> ModelParseOutcome {
    let mut faults = Vec::new();
    if title.trim().is_empty() {
        faults.push(
            Fault::new(
                "title: must not be blank",
                "provide a concise non-empty title",
            )
            .with_place("title")
            .with_cause(Cause::Model),
        );
    }
    let expected_ids: Vec<&str> = skeleton.parts.iter().map(|p| p.id.as_str()).collect();
    let expected_list = expected_ids.join(", ");
    let mut by_id: BTreeMap<String, ModelPartEntry> = BTreeMap::new();
    for entry in ans_parts {
        if !expected_ids.contains(&entry.id.as_str()) {
            faults.push(
                Fault::new(
                    format!("unknown part id {:?}", entry.id),
                    format!("use only the skeleton part ids: {expected_list}"),
                )
                .with_place(format!("part:{}", entry.id))
                .with_cause(Cause::Model),
            );
            continue;
        }
        if by_id.contains_key(&entry.id) {
            faults.push(
                Fault::new(
                    format!("duplicate part id {:?}", entry.id),
                    format!("include part {:?} only once", entry.id),
                )
                .with_place(format!("part:{}", entry.id))
                .with_cause(Cause::Model),
            );
            continue;
        }
        if entry.about.trim().is_empty() {
            faults.push(
                Fault::new(
                    format!("part {:?}: about must not be blank", entry.id),
                    format!("fill in a non-empty purpose for part {:?}", entry.id),
                )
                .with_place(format!("part:{}", entry.id))
                .with_cause(Cause::Model),
            );
        }
        by_id.insert(entry.id.clone(), entry);
    }
    for sp in &skeleton.parts {
        if !by_id.contains_key(&sp.id) {
            faults.push(
                Fault::new(
                    format!("missing skeleton part {:?}", sp.id),
                    format!("include part {:?} in parts[]", sp.id),
                )
                .with_place(format!("part:{}", sp.id))
                .with_cause(Cause::Model),
            );
        }
    }
    if !faults.is_empty() {
        return ModelParseOutcome::Faults(faults);
    }

    let parts = skeleton
        .parts
        .iter()
        .map(|sp| {
            let ans = by_id.remove(&sp.id).expect("verified present");
            OutlinePartDraft {
                id: sp.id.clone(),
                about: ans.about,
                role: sp.role.clone(),
                mode: sp.mode.clone(),
                level: Some(sp.level),
                size: sp.size.or(ans.size).unwrap_or(0),
                share: sp.share,
                transition: sp.transition.clone(),
                presence: sp.presence.clone(),
                slot: sp.slot.clone(),
                beats: if ans.beats.is_empty() {
                    sp.beats.clone()
                } else {
                    ans.beats
                },
                notes: ans.notes,
            }
        })
        .collect();

    ModelParseOutcome::Draft(OutlineDraft {
        title,
        summary,
        aim: None,
        progression: None,
        flow: None,
        unit: None,
        parts,
    })
}

struct SplitAnswer {
    title: String,
    summary: Option<String>,
    parts: Vec<ModelPartEntry>,
}

fn read_for_skeleton<T: DeserializeOwned + JsonSchema>(
    bytes: &[u8],
    skel: &OutlineSkeleton,
    split: fn(T) -> SplitAnswer,
) -> ModelParseOutcome {
    match answer::read::<T>(bytes) {
        Ok(ans) => {
            let split = split(ans);
            merge_skeleton_parts(skel, split.title, split.summary, split.parts)
        }
        Err(fault) => ModelParseOutcome::Faults(faults_from_answer(fault)),
    }
}

/// Reads raw model output bytes via `cgs::answer::read` against `skeleton` (when present) or
/// `OutlineDraft`, returning either an `OutlineDraft` or `Cause::Model` faults for the next round.
pub fn read_model_answer(bytes: &[u8], skeleton: Option<&OutlineSkeleton>) -> ModelParseOutcome {
    match skeleton {
        Some(skel) if skel.mode == SkeletonMode::WordsOnly => {
            read_for_skeleton::<OutlineWordsAnswer>(bytes, skel, |a| SplitAnswer {
                title: a.title,
                summary: a.summary,
                parts: a
                    .parts
                    .into_iter()
                    .map(|p| ModelPartEntry {
                        id: p.id,
                        about: p.about,
                        size: None,
                        beats: p.beats,
                        notes: p.notes,
                    })
                    .collect(),
            })
        }
        Some(skel) => read_for_skeleton::<OutlineSizedWordsAnswer>(bytes, skel, |a| SplitAnswer {
            title: a.title,
            summary: a.summary,
            parts: a
                .parts
                .into_iter()
                .map(|p| ModelPartEntry {
                    id: p.id,
                    about: p.about,
                    size: Some(p.size),
                    beats: p.beats,
                    notes: p.notes,
                })
                .collect(),
        }),
        None => match answer::read::<OutlineDraft>(bytes) {
            Ok(draft) => ModelParseOutcome::Draft(draft),
            Err(fault) => ModelParseOutcome::Faults(faults_from_answer(fault)),
        },
    }
}

fn parse_markdown_outline(raw: &str, plan: &EffectivePlan, brief: &Brief) -> Result<OutlineDraft> {
    let mut title = None;
    let mut summary = None;
    let mut parts: Vec<OutlinePartDraft> = Vec::new();
    let mut current: Option<OutlinePartDraft> = None;

    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(h1) = line.strip_prefix("# ")
            && title.is_none()
        {
            title = Some(h1.trim().to_owned());
            continue;
        }
        let hashes = line.bytes().take_while(|&b| b == b'#').count();
        if hashes >= 2 && line.as_bytes().get(hashes) == Some(&b' ') {
            if let Some(prev) = current.take() {
                parts.push(prev);
            }
            let heading = line[hashes + 1..].trim();
            let (id, size) = parse_heading_meta(heading);
            current = Some(OutlinePartDraft {
                id,
                about: String::new(),
                role: None,
                mode: None,
                level: Some((hashes as u32).saturating_sub(1)),
                size: size.unwrap_or(0),
                share: None,
                transition: None,
                presence: None,
                slot: None,
                beats: Vec::new(),
                notes: Vec::new(),
            });
            continue;
        }
        if let Some(part) = current.as_mut() {
            if let Some(meta) = line.strip_prefix("- ") {
                apply_meta_line(part, meta);
            } else if part.about.is_empty() {
                part.about = line.to_owned();
            } else {
                part.notes.push(line.to_owned());
            }
        } else if summary.is_none() && !line.starts_with('-') {
            summary = Some(line.to_owned());
        }
    }
    if let Some(last) = current.take() {
        parts.push(last);
    }
    if parts.is_empty() {
        return Err(Refusal::invalid(
            "outline markdown must contain at least one `## <part-id>` section",
        ));
    }
    Ok(OutlineDraft {
        title: title
            .or_else(|| brief.title.clone())
            .unwrap_or_else(|| brief.topic.clone()),
        summary,
        aim: Some(plan.aim.clone()),
        progression: plan.progression.clone(),
        flow: Some(plan.flow),
        unit: Some(plan.unit.clone()),
        parts,
    })
}

fn parse_heading_meta(heading: &str) -> (String, Option<u64>) {
    if let Some((left, paren)) = heading.rsplit_once('(')
        && let Some(inner) = paren.strip_suffix(')')
    {
        let size = inner
            .split_whitespace()
            .next()
            .and_then(|tok| tok.parse::<u64>().ok());
        return (slugify_id(left.trim()), size);
    }
    (slugify_id(heading), None)
}

fn slugify_id(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_owned()
}

fn is_pipe_meta_segment(segment: &str) -> bool {
    let Some((k, v)) = segment.split_once(':') else {
        return false;
    };
    !v.trim().is_empty()
        && matches!(
            k.trim().to_ascii_lowercase().as_str(),
            "role" | "mode" | "size" | "share" | "transition" | "presence" | "slot"
        )
}

fn apply_meta_key_val(part: &mut OutlinePartDraft, segment: &str) {
    let Some((k, v)) = segment.split_once(':') else {
        part.notes.push(segment.to_owned());
        return;
    };
    let val = v.trim();
    match k.trim().to_ascii_lowercase().as_str() {
        "role" if !val.is_empty() => part.role = Some(val.to_owned()),
        "mode" if !val.is_empty() => part.mode = Some(val.to_owned()),
        "size" => {
            if let Some(n) = val.split_whitespace().next().and_then(|s| s.parse().ok()) {
                part.size = n;
            }
        }
        "share" => {
            if let Some(s) = val
                .trim_end_matches('%')
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|s| s.is_finite())
            {
                part.share = Some(s);
            }
        }
        "transition" if !val.is_empty() => part.transition = Some(val.to_owned()),
        "presence" if !val.is_empty() => part.presence = Some(val.to_owned()),
        "slot" if !val.is_empty() => part.slot = Some(val.to_owned()),
        "purpose" | "about" if !val.is_empty() => part.about = val.to_owned(),
        "beats" => {
            for beat in val.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                part.beats.push(beat.to_owned());
            }
        }
        _ => part.notes.push(segment.to_owned()),
    }
}

fn apply_meta_line(part: &mut OutlinePartDraft, line: &str) {
    if line.contains('|') {
        let segments: Vec<&str> = line
            .split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if !segments.is_empty() && segments.iter().all(|s| is_pipe_meta_segment(s)) {
            for seg in segments {
                apply_meta_key_val(part, seg);
            }
            return;
        }
    }
    apply_meta_key_val(part, line);
}

/// Parses a JSON or Markdown outline draft from caller-written text.
pub fn parse_text_draft(raw: &str, plan: &EffectivePlan, brief: &Brief) -> Result<OutlineDraft> {
    let body = raw.trim();
    if body.is_empty() {
        return Err(Refusal::invalid("empty outline answer"));
    }
    let after_fence = body
        .strip_prefix("```")
        .and_then(|rest| rest.find('\n').map(|i| rest[i + 1..].trim_start()))
        .unwrap_or(body);
    if after_fence.starts_with('{') || after_fence.starts_with('[') {
        return answer::read::<OutlineDraft>(body.as_bytes())
            .map_err(|fault| Refusal::invalid(format!("invalid JSON outline answer: {fault}")));
    }
    let md = if body.starts_with("```") {
        after_fence
            .trim_end()
            .strip_suffix("```")
            .unwrap_or(after_fence)
            .trim()
    } else {
        body
    };
    parse_markdown_outline(md, plan, brief)
}

/// Converts a `WrittenOutline` into an `OutlineDraft`.
pub fn draft_from_written(
    written: &WrittenOutline,
    plan: &EffectivePlan,
    brief: &Brief,
) -> Result<OutlineDraft> {
    match written {
        WrittenOutline::Structured(d) => Ok(d.clone()),
        WrittenOutline::Text(txt) => parse_text_draft(txt, plan, brief),
    }
}

/// Normalizes a draft into a complete `OutlineDoc` using the effective `cdso` plan and story context.
pub fn normalize_doc(
    draft: OutlineDraft,
    plan: &EffectivePlan,
    brief: &Brief,
    story: Option<&StoryContext>,
) -> OutlineDoc {
    let flow = draft.flow.unwrap_or(plan.flow);
    let aim = draft.aim.unwrap_or_else(|| plan.aim.clone());
    let progression = draft.progression.or_else(|| plan.progression.clone());
    let unit = draft.unit.unwrap_or_else(|| plan.unit.clone());

    let total_parts = draft.parts.len();
    let matched_specs: Vec<_> = draft
        .parts
        .iter()
        .map(|p| {
            plan.resolved
                .parts
                .iter()
                .find(|spec| p.slot.as_deref() == Some(spec.id.as_str()) || spec.id == p.id)
        })
        .collect();
    let resolved_levels: Vec<u32> = draft
        .parts
        .iter()
        .zip(matched_specs.iter())
        .map(|(p, matched)| p.level.unwrap_or_else(|| matched.map_or(1, |m| m.level)))
        .collect();

    let mut parts: Vec<OutlinePart> = draft
        .parts
        .into_iter()
        .enumerate()
        .map(|(idx, p)| {
            let matched = matched_specs[idx];
            let level = resolved_levels[idx];
            let role = p.role.or_else(|| matched.and_then(|m| m.role.clone()));
            let mode = p.mode.or_else(|| matched.and_then(|m| m.mode.clone()));
            let is_final = idx + 1 == total_parts;
            let is_branch_end = flow == FlowKind::Branching
                && level >= 2
                && resolved_levels
                    .get(idx + 1)
                    .is_some_and(|&next| next < level);
            let can_inherit_transition =
                flow != FlowKind::RandomAccess && !is_final && !is_branch_end;
            let transition = p.transition.or_else(|| {
                can_inherit_transition
                    .then(|| matched.and_then(|m| m.transition.clone()))
                    .flatten()
            });
            let presence = p.presence.or_else(|| {
                matched
                    .filter(|m| m.presence_explicit)
                    .map(|m| m.presence.as_str().to_owned())
            });
            OutlinePart {
                id: p.id,
                about: p.about,
                role,
                mode,
                level,
                size: p.size,
                share: p.share,
                transition,
                presence,
                slot: p.slot,
                beats: p.beats,
                notes: p.notes,
            }
        })
        .collect();

    let total = spine_total(&parts);
    for p in &mut parts {
        if p.share.is_none() {
            if flow == FlowKind::Branching && p.level >= 2 {
                p.share = Some(0.0);
            } else if total > 0 && p.level == 1 {
                p.share = Some(round2((p.size as f64 / total as f64) * 100.0));
            }
        }
    }

    let summary = draft
        .summary
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{} ({} parts, {total} {unit})", brief.topic, parts.len()));

    let story_link = story.map(|s| StoryLink {
        work: s.work.clone(),
        version: s.version,
        beats: s.beats.clone(),
    });

    OutlineDoc {
        contract: CONTRACT,
        // How a heading is written is the tone's to say, and code does it: no round of a model for it.
        title: plan.resolved.tone.rewrite_heading(&draft.title).text,
        summary,
        aim,
        progression,
        flow,
        unit,
        total_size: total,
        character: plan.resolved.character.clone(),
        signature: plan.resolved.signature.clone(),
        story: story_link,
        parts,
    }
}

/// Renders an `OutlineDoc` to readable Markdown (`outline.md`).
pub fn to_markdown(doc: &OutlineDoc) -> String {
    let mut lines = vec![
        format!("# {}", doc.title),
        String::new(),
        doc.summary.clone(),
        String::new(),
    ];
    let prog = doc.progression.as_deref().unwrap_or("none");
    lines.push(format!(
        "- Aim: {} | Progression: {} | Flow: {} | Budget: {} {}",
        doc.aim,
        prog,
        doc.flow.as_str(),
        doc.total_size,
        doc.unit
    ));
    if !doc.character.is_empty() {
        lines.push(format!("- Character: {}", doc.character.join(", ")));
    }
    if let Some(sig) = &doc.signature {
        lines.push(format!("- Signature: {sig}"));
    }
    if let Some(story) = &doc.story {
        let label = story.work.as_deref().unwrap_or("story input");
        lines.push(format!(
            "- Story: {label}{}",
            if story.beats.is_empty() {
                String::new()
            } else {
                format!(" (beats: {})", story.beats.join(", "))
            }
        ));
    }
    for part in &doc.parts {
        lines.push(String::new());
        let hashes = "#".repeat((part.level as usize).saturating_add(1).min(6));
        lines.push(format!("{hashes} {} ({} {})", part.id, part.size, doc.unit));
        let mut meta = Vec::new();
        if let Some(r) = &part.role {
            meta.push(format!("role: {r}"));
        }
        if let Some(m) = &part.mode {
            meta.push(format!("mode: {m}"));
        }
        if let Some(s) = part.share {
            meta.push(format!("share: {s:.1}%"));
        }
        if let Some(t) = &part.transition {
            meta.push(format!("transition: {t}"));
        }
        if let Some(p) = &part.presence {
            meta.push(format!("presence: {p}"));
        }
        if !meta.is_empty() {
            lines.push(format!("- {}", meta.join(" | ")));
        }
        lines.push(String::new());
        lines.push(part.about.clone());
        if !part.beats.is_empty() {
            lines.push(format!("- Beats: {}", part.beats.join(", ")));
        }
        for note in &part.notes {
            lines.push(format!("- {note}"));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

/// Emits the required `part` summary mark plus one `part:<id>` mark per part with purpose
/// (`words`) and length (`length`).
pub fn build_marks(doc: &OutlineDoc) -> Vec<Mark> {
    let unit_lower = doc.unit.to_ascii_lowercase();
    let is_seconds = unit_lower == "seconds";
    let is_pages = unit_lower == "pages";
    let part_kind = if is_seconds {
        MarkKind::Time
    } else if is_pages {
        MarkKind::Page
    } else {
        MarkKind::Place
    };
    let total_length = if is_seconds {
        doc.total_size.saturating_mul(1000)
    } else {
        doc.total_size
    };
    let mut marks = vec![Mark {
        id: "part".to_owned(),
        kind: MarkKind::Place,
        position: MarkPosition::Number(i64::try_from(doc.parts.len()).unwrap_or(i64::MAX)),
        length: i64::try_from(total_length).ok().map(|_| total_length),
        words: Some(format!("{}: {}", doc.aim, doc.title)),
    }];

    let mut seen_ids = BTreeSet::new();
    let mut cursor: i64 = if is_pages { 1 } else { 0 };
    for part in &doc.parts {
        let len = if is_seconds {
            part.size.saturating_mul(1000)
        } else {
            part.size
        };
        let pos = if part.level == 1 {
            let start = cursor;
            let step = i64::try_from(len).unwrap_or(i64::MAX);
            cursor = cursor.saturating_add(step);
            MarkPosition::Number(start)
        } else {
            MarkPosition::Text(format!("sub:{}", part.id))
        };
        // Skip duplicate `part:<id>` marks so `cgs` does not abort `Unavailable` before
        // `o.format` can report duplicate part identifiers.
        if seen_ids.insert(part.id.clone()) {
            marks.push(Mark {
                id: format!("part:{}", part.id),
                kind: part_kind,
                position: pos,
                length: i64::try_from(len).ok().map(|_| len),
                words: Some(part.about.clone()),
            });
        }
    }
    marks
}
