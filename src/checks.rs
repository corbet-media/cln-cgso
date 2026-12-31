//! Byte-measured structural and budget checks for `cgso` and `cdsq` `outline` code checks.

use std::collections::{BTreeMap, BTreeSet};

use cgs::descriptions::EntryView;
use cgs::door::Usual;
use cgs::kit::{Check, Fault, Finding, Made, Make};
use cgs::noun::{By, CdsqAnswer, MarkKind, Order};
use cgs::reason::ReasonCode;
use cgs_tone::{CheckOptions, CheckOutcome};

use crate::brief::{Brief, FlowKind};
use crate::outline::{
    ModelParseOutcome, OutlineDoc, OutlinePart, lay_out_skeleton, read_model_answer, spine_total,
};
use crate::style::{EffectivePlan, Presence, ResolvedOutline};
use crate::usual;

pub const CHECKS: [(&str, ReasonCode); 11] = [
    ("o.format", ReasonCode::Format),
    ("o.marks", ReasonCode::Mark),
    ("o.unit", ReasonCode::OffStyle),
    ("o.size", ReasonCode::Size),
    ("o.part_size", ReasonCode::Size),
    ("o.share", ReasonCode::OffStyle),
    ("o.level", ReasonCode::OffStyle),
    ("o.structure", ReasonCode::OffStyle),
    ("o.language_tag", ReasonCode::Language),
    ("o.prefer_words", ReasonCode::OffStyle),
    ("o.heading_case", ReasonCode::Type),
];

fn ans(category: &str, field: &str, measure: &str) -> CdsqAnswer {
    CdsqAnswer {
        category: category.to_owned(),
        field: field.to_owned(),
        measure: Some(measure.to_owned()),
    }
}

/// `cdsq` code checks directly answered by each declared `cgso` check.
pub fn cdsq_answers(id: &str) -> Vec<CdsqAnswer> {
    match id {
        "o.unit" => vec![ans("outline", "unit", "structure.unit")],
        "o.size" => vec![ans("outline", "size", "structure.total_size")],
        "o.part_size" => vec![ans("outline", "part-size", "structure.part_size")],
        "o.share" => vec![ans("outline", "share", "structure.part_share")],
        "o.level" => vec![ans("outline", "level", "structure.part_level")],
        "o.language_tag" => vec![ans("tone", "language-tag", "text.language_tag")],
        "o.prefer_words" => vec![ans("tone", "prefer-words", "text.prefer_words")],
        "o.heading_case" => vec![ans("tone", "heading-case", "text.heading_case")],
        _ => Vec::new(),
    }
}

struct OCheck(&'static str, ReasonCode);

impl Check for OCheck {
    fn id(&self) -> &str {
        self.0
    }
    fn code(&self) -> ReasonCode {
        self.1
    }
    fn commit(&self) -> Option<String> {
        option_env!("CGS_BUILD_COMMIT").map(str::to_owned)
    }
    fn run(&self, made: &Made, make: &Make<'_>) -> Finding {
        evaluate_with_usual(self.0, make.order, make.entries, make.design.usual(), made)
    }
}

pub fn all() -> Vec<Box<dyn Check>> {
    CHECKS
        .iter()
        .map(|&(id, code)| Box::new(OCheck(id, code)) as Box<dyn Check>)
        .collect()
}

/// Evaluates any declared `cgso` check without requiring a `Make` runtime context.
pub fn evaluate(
    id: &str,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    made: &Made,
) -> Finding {
    evaluate_with_usual(id, order, entries, usual::copy(), made)
}

/// The same, from what the door says counts when nobody says anything.
fn evaluate_with_usual(
    id: &str,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
    made: &Made,
) -> Finding {
    match id {
        "o.format" => check_format(made, order, entries, usual),
        "o.marks" => check_marks(made),
        "o.unit" => check_unit(made, order, entries, usual),
        "o.size" => check_size(made, order, entries, usual),
        "o.part_size" => check_part_size(made, order, entries, usual),
        "o.share" => check_share(made, order, entries, usual),
        "o.level" => check_level(made, order, entries, usual),
        "o.structure" => check_structure(made, order, entries, usual),
        "o.language_tag" => check_tone_field(
            made,
            order,
            entries,
            usual,
            "language-tag",
            "cdsq.tone.language-tag",
        ),
        "o.prefer_words" => check_tone_field(
            made,
            order,
            entries,
            usual,
            "prefer-words",
            "cdsq.tone.prefer-words",
        ),
        "o.heading_case" => check_tone_field(
            made,
            order,
            entries,
            usual,
            "heading-case",
            "cdsq.tone.heading-case",
        ),
        other => Finding::fail(format!("unknown check id {other:?}")),
    }
}

fn check_tone_field(
    made: &Made,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
    tone_field: &str,
    cdsq_id: &str,
) -> Finding {
    if made
        .not_followed
        .iter()
        .any(|nf| nf.category == "tone" && nf.field == tone_field)
        && !(tone_field == "language-tag" && order.language.is_some())
    {
        return Finding::Unproven {
            note: format!("tone.{tone_field} was not followed"),
        };
    }
    let Ok(doc) = parse_doc(made) else {
        return unproven_malformed();
    };
    let Some(raw_md) = find_output(made, "text/markdown").and_then(|b| std::str::from_utf8(b).ok())
    else {
        return unproven_malformed();
    };
    let Ok(resolved) =
        ResolvedOutline::from_entries_with_usual(entries, order.language.as_deref(), usual)
    else {
        return Finding::Unproven {
            note: format!("unable to resolve tone for {tone_field} check"),
        };
    };
    let known_proper: Vec<&str> = resolved
        .brand
        .as_ref()
        .into_iter()
        .flat_map(|b| {
            [b.display_name.as_deref(), b.short_name.as_deref()]
                .into_iter()
                .flatten()
        })
        .collect();
    let is_heading = tone_field == "heading-case";
    let text_to_check = if is_heading {
        doc.title.as_str()
    } else {
        raw_md
    };
    let opts = CheckOptions {
        language_override: order.language.as_deref(),
        bare_title: is_heading,
        is_sung: false,
        known_proper_nouns: &known_proper,
    };
    match cgs_tone::check(cdsq_id, &resolved.tone, text_to_check, &opts) {
        CheckOutcome::Pass => Finding::Pass,
        CheckOutcome::Fail(faults) => Finding::Faults(
            faults
                .into_iter()
                .map(|f| Fault::new(f.note, f.fix).with_place(f.place))
                .collect(),
        ),
        CheckOutcome::Unproven { reason } => Finding::Unproven { note: reason },
    }
}

fn is_outline_unfollowed(made: &Made, field: &str) -> bool {
    made.not_followed
        .iter()
        .any(|nf| nf.category == "outline" && nf.field == field)
}

fn has_outline_example_override(plan: &EffectivePlan, field: &str) -> bool {
    plan.resolved
        .example_overrides
        .iter()
        .any(|ov| ov.category == "outline" && ov.field == field)
}

fn has_outline_part_example_override(plan: &EffectivePlan, field: &str, part_id: &str) -> bool {
    plan.resolved.example_overrides.iter().any(|ov| {
        ov.category == "outline"
            && ov.field == field
            && ov.part.as_deref().is_none_or(|p| p == part_id)
    })
}

fn find_output<'a>(made: &'a Made, media_type: &str) -> Option<&'a [u8]> {
    made.outputs
        .iter()
        .find(|o| o.role == "outline" && o.media_type == media_type)
        .map(|o| o.bytes.as_slice())
}

fn parse_doc(made: &Made) -> Result<OutlineDoc, Fault> {
    let Some(bytes) = find_output(made, "application/json") else {
        return Err(Fault::new(
            "missing JSON outline output",
            "emit an application/json output with role \"outline\"",
        ));
    };
    serde_json::from_slice::<OutlineDoc>(bytes).map_err(|e| {
        Fault::new(
            format!("outline JSON does not match OutlineDoc schema: {e}"),
            "return valid outline JSON matching the schema",
        )
    })
}

fn resolve_plan(
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
) -> Option<EffectivePlan> {
    let brief = Brief::from_map(&order.brief).ok()?;
    let resolved =
        ResolvedOutline::from_entries_with_usual(entries, order.language.as_deref(), usual).ok()?;
    Some(resolved.into_plan(&brief, order.rough))
}

fn skeleton_for_made(
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
    made: &Made,
) -> Option<crate::outline::OutlineSkeleton> {
    let brief = Brief::from_map(&order.brief).ok()?;
    let mut plan = resolve_plan(order, entries, usual)?;
    for nf in &made.not_followed {
        plan.clear_followed_field(&nf.category, &nf.field);
    }
    lay_out_skeleton(&plan, &brief)
}

fn match_part_spec<'a>(
    part: &OutlinePart,
    plan: &'a EffectivePlan,
) -> Option<&'a crate::style::ResolvedPartSpec> {
    let slot_id = part.slot.as_deref().unwrap_or(part.id.as_str());
    plan.resolved.parts.iter().find(|spec| spec.id == slot_id)
}

fn check_format(
    made: &Made,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
) -> Finding {
    if matches!(made.by, By::Model { .. }) && find_output(made, "application/json").is_none() {
        let Some(bytes) = find_output(made, "text/plain") else {
            return Finding::Faults(vec![Fault::new(
                "missing outline output",
                "emit an outline output",
            )]);
        };
        let skeleton = skeleton_for_made(order, entries, usual, made);
        if let ModelParseOutcome::Faults(faults) = read_model_answer(bytes, skeleton.as_ref()) {
            return Finding::Faults(faults);
        }
    }
    let mut faults = Vec::new();
    let doc = match parse_doc(made) {
        Ok(d) => d,
        Err(f) => {
            faults.push(f);
            return Finding::Faults(faults);
        }
    };
    if doc.title.trim().is_empty() {
        faults.push(Fault::new(
            "outline title is blank",
            "set a non-empty title on the outline",
        ));
    }
    if doc.parts.is_empty() {
        faults.push(Fault::new(
            "outline has no parts",
            "include at least one part with id, about, level, and size",
        ));
    }
    let mut ids = BTreeSet::new();
    for (idx, p) in doc.parts.iter().enumerate() {
        if p.id.trim().is_empty() {
            faults.push(
                Fault::new(
                    format!("part[{idx}] has blank id"),
                    "give every part a unique non-empty id",
                )
                .with_place(format!("parts[{idx}]")),
            );
        } else if !ids.insert(p.id.as_str()) {
            faults.push(
                Fault::new(
                    format!("duplicate part id {:?}", p.id),
                    format!(
                        "give part {:?} a distinct id (and use slot to name a repeated template)",
                        p.id
                    ),
                )
                .with_place(format!("part:{}", p.id)),
            );
        }
        if p.about.trim().is_empty() {
            faults.push(
                Fault::new(
                    format!("part {:?} has blank purpose (about)", p.id),
                    format!("describe the structural purpose of part {:?}", p.id),
                )
                .with_place(format!("part:{}", p.id)),
            );
        }
    }
    match find_output(made, "text/markdown").and_then(|b| std::str::from_utf8(b).ok()) {
        None => faults.push(Fault::new(
            "missing or non-UTF-8 Markdown outline output",
            "emit a valid UTF-8 text/markdown output with role \"outline\"",
        )),
        Some(md) => {
            if !md.contains(&format!("# {}", doc.title)) {
                faults.push(Fault::new(
                    "outline.md is missing top heading for title",
                    "render `# <title>` at the top of outline.md",
                ));
            }
            for p in &doc.parts {
                if !md.contains(&p.id) {
                    faults.push(
                        Fault::new(
                            format!("outline.md omits part {:?}", p.id),
                            format!("include a heading and purpose for part {:?}", p.id),
                        )
                        .with_place(format!("part:{}", p.id)),
                    );
                }
            }
        }
    }
    if faults.is_empty() {
        Finding::Pass
    } else {
        Finding::Faults(faults)
    }
}

fn unproven_malformed() -> Finding {
    Finding::Unproven {
        note: "outline JSON failed format check; unmeasured".to_owned(),
    }
}

fn check_marks(made: &Made) -> Finding {
    let Ok(doc) = parse_doc(made) else {
        return unproven_malformed();
    };
    let mut faults = Vec::new();
    let expected_kind = match doc.unit.to_ascii_lowercase().as_str() {
        "seconds" => MarkKind::Time,
        "pages" => MarkKind::Page,
        _ => MarkKind::Place,
    };
    if !made
        .marks
        .iter()
        .any(|m| m.id == "part" && m.kind == MarkKind::Place)
    {
        faults.push(Fault::new(
            "missing required summary mark \"part\" (place)",
            "emit the summary mark with id \"part\" and kind \"place\"",
        ));
    }
    for p in &doc.parts {
        let mark_id = format!("part:{}", p.id);
        let expected_len = if expected_kind == MarkKind::Time {
            p.size.saturating_mul(1000)
        } else {
            p.size
        };
        let expected_opt = i64::try_from(expected_len).ok().map(|_| expected_len);
        match made.marks.iter().find(|m| m.id == mark_id) {
            None => faults.push(
                Fault::new(
                    format!("missing mark {mark_id:?}"),
                    format!("emit mark {mark_id:?} with purpose and length"),
                )
                .with_place(mark_id),
            ),
            Some(m) => {
                if m.kind != expected_kind {
                    faults.push(
                        Fault::new(
                            format!(
                                "mark {mark_id:?} has kind {:?}, expected {expected_kind:?}",
                                m.kind
                            ),
                            format!("use mark kind {expected_kind:?} for unit {:?}", doc.unit),
                        )
                        .with_place(mark_id.clone()),
                    );
                }
                if expected_opt.is_none() || m.length != expected_opt {
                    faults.push(
                        Fault::new(
                            format!(
                                "mark {mark_id:?} length {:?} does not match {expected_len}",
                                m.length
                            ),
                            "compute mark length directly from part.size (within i64 range)",
                        )
                        .with_place(mark_id.clone()),
                    );
                }
                if m.words.as_deref().is_none_or(|w| w.trim().is_empty()) {
                    faults.push(
                        Fault::new(
                            format!("mark {mark_id:?} has no purpose (words)"),
                            "copy part.about into mark.words",
                        )
                        .with_place(mark_id),
                    );
                }
            }
        }
    }
    if faults.is_empty() {
        Finding::Pass
    } else {
        Finding::Faults(faults)
    }
}

fn check_unit(
    made: &Made,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
) -> Finding {
    let Ok(doc) = parse_doc(made) else {
        return unproven_malformed();
    };
    let Some(plan) = resolve_plan(order, entries, usual) else {
        return Finding::Unproven {
            note: "unable to resolve outline plan for unit check".to_owned(),
        };
    };
    if doc.unit.trim().is_empty() {
        return Finding::Faults(vec![Fault::new(
            "outline unit is blank",
            format!("set unit to {:?}", plan.unit),
        )]);
    }
    if !plan.has_brief_unit
        && (is_outline_unfollowed(made, "unit") || has_outline_example_override(&plan, "unit"))
    {
        return Finding::Unproven {
            note: "outline.unit was not followed or set via example override".to_owned(),
        };
    }
    if doc.unit != plan.unit {
        Finding::Faults(vec![Fault::new(
            format!(
                "outline unit {:?} does not match expected {:?}",
                doc.unit, plan.unit
            ),
            format!("budget all parts in {:?}", plan.unit),
        )])
    } else {
        Finding::Pass
    }
}

fn check_size(
    made: &Made,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
) -> Finding {
    let Ok(doc) = parse_doc(made) else {
        return unproven_malformed();
    };
    let Some(plan) = resolve_plan(order, entries, usual) else {
        return Finding::Unproven {
            note: "unable to resolve outline plan for size check".to_owned(),
        };
    };
    let mut faults = Vec::new();
    let measured = spine_total(&doc.parts);
    if doc.total_size != measured {
        faults.push(Fault::new(
            format!(
                "declared totalSize {} disagrees with summed spine size {}",
                doc.total_size, measured
            ),
            format!("set totalSize to {measured}"),
        ));
    }
    if measured == 0 {
        faults.push(Fault::new(
            "total outline size is 0",
            format!("allocate positive {} across parts", plan.unit),
        ));
    }
    let size_unmeasured = !plan.has_brief_size
        && (plan.size_dropped_by_unit_override
            || is_outline_unfollowed(made, "size")
            || has_outline_example_override(&plan, "size"));
    if !size_unmeasured
        && let Some([min, max]) = plan.size
        && (measured < min || measured > max)
    {
        faults.push(Fault::new(
            format!(
                "measured total size {measured} {} is outside target range [{min}, {max}]",
                plan.unit
            ),
            format!(
                "adjust part sizes so the spine sums to {min}..={max} {}",
                plan.unit
            ),
        ));
    }
    if !faults.is_empty() {
        Finding::Faults(faults)
    } else if size_unmeasured {
        Finding::Unproven {
            note: "outline.size budget skipped or unfollowed".to_owned(),
        }
    } else {
        Finding::Pass
    }
}

fn check_part_size(
    made: &Made,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
) -> Finding {
    let Ok(doc) = parse_doc(made) else {
        return unproven_malformed();
    };
    let Some(plan) = resolve_plan(order, entries, usual) else {
        return Finding::Unproven {
            note: "unable to resolve outline plan for part-size check".to_owned(),
        };
    };
    let mut faults = Vec::new();
    let global_unfollowed = is_outline_unfollowed(made, "part-size");
    let any_example = has_outline_example_override(&plan, "part-size");
    if !plan.unit_overridden && !global_unfollowed {
        for p in &doc.parts {
            if let Some(spec) = match_part_spec(p, &plan)
                && !has_outline_part_example_override(&plan, "part-size", &spec.id)
                && let Some([min, max]) = spec.part_size
                && (p.size < min || p.size > max)
            {
                faults.push(
                    Fault::new(
                        format!(
                            "part {:?} size {} {} is outside budgeted part-size [{min}, {max}]",
                            p.id, p.size, doc.unit
                        ),
                        format!("resize part {:?} to {min}..={max} {}", p.id, doc.unit),
                    )
                    .with_place(format!("part:{}", p.id)),
                );
            }
        }
    }
    // Under linear flow, direct level (k + 1) children must fit inside their level k parent.
    if doc.flow == FlowKind::Linear {
        for idx in 0..doc.parts.len() {
            let parent = &doc.parts[idx];
            if parent.level == 0 {
                continue;
            }
            let target_child_level = parent.level.saturating_add(1);
            let mut has_child = false;
            let mut child_sum = 0u64;
            for child in &doc.parts[idx + 1..] {
                if child.level <= parent.level {
                    break;
                }
                if child.level == target_child_level {
                    has_child = true;
                    child_sum = child_sum.saturating_add(child.size);
                }
            }
            if has_child && child_sum > parent.size {
                faults.push(
                    Fault::new(
                        format!(
                            "linear level-{} sub-parts under {:?} sum to {child_sum} {}, exceeding parent size {}",
                            target_child_level, parent.id, doc.unit, parent.size
                        ),
                        format!(
                            "keep direct sub-parts under {:?} within <= {} {}",
                            parent.id, parent.size, doc.unit
                        ),
                    )
                    .with_place(format!("part:{}", parent.id)),
                );
            }
        }
    }
    if !faults.is_empty() {
        Finding::Faults(faults)
    } else if plan.part_size_dropped_by_unit_override || global_unfollowed || any_example {
        Finding::Unproven {
            note: "outline.part-size bounds skipped or unfollowed".to_owned(),
        }
    } else {
        Finding::Pass
    }
}

fn check_share(
    made: &Made,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
) -> Finding {
    let Ok(doc) = parse_doc(made) else {
        return unproven_malformed();
    };
    let Some(plan) = resolve_plan(order, entries, usual) else {
        return Finding::Unproven {
            note: "unable to resolve outline plan for share check".to_owned(),
        };
    };
    let total = spine_total(&doc.parts);
    if total == 0 {
        return Finding::Unproven {
            note: "cannot compute percentage share when spine total size is 0".to_owned(),
        };
    }
    let mut faults = Vec::new();
    let mut pooled_spine: BTreeMap<String, u64> = BTreeMap::new();
    for (idx, p) in doc.parts.iter().enumerate() {
        let key = p.slot.as_deref().unwrap_or(p.id.as_str()).to_owned();
        if p.level == 1 {
            let entry = pooled_spine.entry(key).or_default();
            *entry = entry.saturating_add(p.size);
        }
        let Some(declared_share) = p.share else {
            continue;
        };
        if !declared_share.is_finite() || !(0.0..=100.0).contains(&declared_share) {
            faults.push(
                Fault::new(
                    format!(
                        "part {:?} declared share {declared_share} is outside 0..=100%",
                        p.id
                    ),
                    "set share within 0.0..=100.0",
                )
                .with_place(format!("part:{}", p.id)),
            );
            continue;
        }
        if doc.flow == FlowKind::Branching && p.level >= 2 {
            if declared_share != 0.0 {
                faults.push(
                    Fault::new(
                        format!(
                            "branching drill-down {:?} (level {}) must have 0% spine share (found {declared_share:.1}%)",
                            p.id, p.level
                        ),
                        "set share to 0 on off-spine branching drill-downs",
                    )
                    .with_place(format!("part:{}", p.id)),
                );
            }
            continue;
        }
        if p.level == 1 {
            let actual = (p.size as f64 / total as f64) * 100.0;
            if (actual - declared_share).abs() > 1.5 {
                faults.push(
                    Fault::new(
                        format!(
                            "part {:?} declared share {declared_share:.1}% disagrees with measured {actual:.1}%",
                            p.id
                        ),
                        format!("set share of {:?} to {actual:.1}% or adjust part size", p.id),
                    )
                    .with_place(format!("part:{}", p.id)),
                );
            }
        } else if doc.flow == FlowKind::Linear && p.level >= 2 {
            let parent = doc.parts[..idx]
                .iter()
                .rev()
                .find(|anc| anc.level == p.level - 1);
            if let Some(anc) = parent
                && anc.size > 0
            {
                let actual = (p.size as f64 / anc.size as f64) * 100.0;
                if (actual - declared_share).abs() > 1.5 {
                    faults.push(
                        Fault::new(
                            format!(
                                "linear sub-part {:?} declared share {declared_share:.1}% disagrees with measured {actual:.1}% of parent {:?}",
                                p.id, anc.id
                            ),
                            format!(
                                "set share of {:?} to {actual:.1}% or adjust sub-part size",
                                p.id
                            ),
                        )
                        .with_place(format!("part:{}", p.id)),
                    );
                }
            }
        }
    }

    let share_unfollowed = is_outline_unfollowed(made, "share");
    let any_share_example = has_outline_example_override(&plan, "share");
    if !share_unfollowed {
        for spec in &plan.resolved.parts {
            if has_outline_part_example_override(&plan, "share", &spec.id) {
                continue;
            }
            let Some([min, max]) = spec.share else {
                continue;
            };
            if doc.flow == FlowKind::Branching && spec.level >= 2 {
                continue;
            }
            if spec.level <= 1 {
                let present = doc
                    .parts
                    .iter()
                    .any(|p| p.slot.as_deref() == Some(spec.id.as_str()) || p.id == spec.id);
                if !present
                    && (min == 0.0
                        || matches!(spec.presence, Presence::Optional | Presence::ZeroOrMore))
                {
                    continue;
                }
                let measured_pct =
                    (*pooled_spine.get(&spec.id).unwrap_or(&0) as f64 / total as f64) * 100.0;
                if measured_pct + 0.05 < min || measured_pct - 0.05 > max {
                    faults.push(
                        Fault::new(
                            format!(
                                "slot {:?} measured share {measured_pct:.1}% is outside budgeted [{min:.1}%, {max:.1}%]",
                                spec.id
                            ),
                            format!(
                                "adjust size of {:?} so its share falls in {min:.1}..={max:.1}%",
                                spec.id
                            ),
                        )
                        .with_place(format!("part:{}", spec.id)),
                    );
                }
            } else if doc.flow == FlowKind::Linear {
                for idx in 0..doc.parts.len() {
                    let parent = &doc.parts[idx];
                    if parent.level != spec.level - 1 {
                        continue;
                    }
                    let mut child_sum = 0u64;
                    let mut matched = false;
                    for child in &doc.parts[idx + 1..] {
                        if child.level <= parent.level {
                            break;
                        }
                        if child.level == spec.level
                            && (child.slot.as_deref() == Some(spec.id.as_str())
                                || child.id == spec.id)
                        {
                            matched = true;
                            child_sum = child_sum.saturating_add(child.size);
                        }
                    }
                    if !matched {
                        continue;
                    }
                    if parent.size == 0 {
                        faults.push(
                            Fault::new(
                                format!(
                                    "sub-slot {:?} under zero-size parent {:?} cannot meet share [{min:.1}%, {max:.1}%]",
                                    spec.id, parent.id
                                ),
                                format!("give parent {:?} positive size", parent.id),
                            )
                            .with_place(format!("part:{}", spec.id)),
                        );
                        continue;
                    }
                    let measured_pct = (child_sum as f64 / parent.size as f64) * 100.0;
                    if measured_pct + 0.05 < min || measured_pct - 0.05 > max {
                        faults.push(
                            Fault::new(
                                format!(
                                    "sub-slot {:?} share {measured_pct:.1}% of parent {:?} is outside budgeted [{min:.1}%, {max:.1}%]",
                                    spec.id, parent.id
                                ),
                                format!(
                                    "adjust size of {:?} inside {:?} to fall in {min:.1}..={max:.1}%",
                                    spec.id, parent.id
                                ),
                            )
                            .with_place(format!("part:{}", spec.id)),
                        );
                    }
                }
            }
        }
    }
    if !faults.is_empty() {
        Finding::Faults(faults)
    } else if share_unfollowed || any_share_example {
        Finding::Unproven {
            note: "outline.share bounds skipped or unfollowed".to_owned(),
        }
    } else {
        Finding::Pass
    }
}

fn check_level(
    made: &Made,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
) -> Finding {
    let Ok(doc) = parse_doc(made) else {
        return unproven_malformed();
    };
    let Some(plan) = resolve_plan(order, entries, usual) else {
        return Finding::Unproven {
            note: "unable to resolve outline plan for level check".to_owned(),
        };
    };
    let mut faults = Vec::new();
    let md = find_output(made, "text/markdown")
        .and_then(|b| std::str::from_utf8(b).ok())
        .unwrap_or_default();
    let level_unfollowed = is_outline_unfollowed(made, "level");
    let any_level_example = has_outline_example_override(&plan, "level");

    let mut prev_level = 0u32;
    for p in &doc.parts {
        if p.level == 0 {
            faults.push(
                Fault::new(
                    format!("part {:?} has level 0 (must be >= 1)", p.id),
                    "set part.level >= 1",
                )
                .with_place(format!("part:{}", p.id)),
            );
        } else if prev_level == 0 && p.level > 1 {
            faults.push(
                Fault::new(
                    format!(
                        "first part {:?} starts at level {} instead of 1",
                        p.id, p.level
                    ),
                    "begin the outline with a level 1 spine part",
                )
                .with_place(format!("part:{}", p.id)),
            );
        } else if p.level > prev_level + 1 {
            faults.push(
                Fault::new(
                    format!(
                        "part {:?} jumps from level {prev_level} to level {}",
                        p.id, p.level
                    ),
                    format!(
                        "nest {:?} at level {} or add an intermediate parent part",
                        p.id,
                        prev_level + 1
                    ),
                )
                .with_place(format!("part:{}", p.id)),
            );
        }
        prev_level = p.level;

        if !level_unfollowed
            && let Some(spec) = match_part_spec(p, &plan)
            && !has_outline_part_example_override(&plan, "level", &spec.id)
            && spec.level_explicit
            && p.level != spec.level
        {
            faults.push(
                Fault::new(
                    format!(
                        "part {:?} sits at level {}, expected level {} from cdso",
                        p.id, p.level, spec.level
                    ),
                    format!("set part {:?} level to {}", p.id, spec.level),
                )
                .with_place(format!("part:{}", p.id)),
            );
        }

        let expected_heading = format!(
            "{} {} (",
            "#".repeat((p.level as usize).saturating_add(1).min(6)),
            p.id
        );
        if !md.is_empty() && !md.contains(&expected_heading) {
            faults.push(
                Fault::new(
                    format!(
                        "outline.md heading for {:?} does not match level {}",
                        p.id, p.level
                    ),
                    format!(
                        "render heading prefix `{}` for {:?}",
                        "#".repeat((p.level as usize).saturating_add(1).min(6)),
                        p.id
                    ),
                )
                .with_place(format!("part:{}", p.id)),
            );
        }
    }
    if !faults.is_empty() {
        Finding::Faults(faults)
    } else if level_unfollowed || any_level_example {
        Finding::Unproven {
            note: "outline.level slot checks skipped or unfollowed".to_owned(),
        }
    } else {
        Finding::Pass
    }
}

fn check_structure(
    made: &Made,
    order: &Order,
    entries: &BTreeMap<String, EntryView>,
    usual: &Usual,
) -> Finding {
    let Ok(doc) = parse_doc(made) else {
        return unproven_malformed();
    };
    let Some(plan) = resolve_plan(order, entries, usual) else {
        return Finding::Unproven {
            note: "unable to resolve outline plan for structure check".to_owned(),
        };
    };
    let mut faults = Vec::new();

    // Presence cardinality against cdso [[part]] slots.
    let spec_count = |spec_id: &str| {
        doc.parts
            .iter()
            .filter(|p| p.slot.as_deref() == Some(spec_id) || p.id == spec_id)
            .count()
    };
    for (s_idx, spec) in plan.resolved.parts.iter().enumerate() {
        let count = spec_count(&spec.id);
        let parent_absent = plan.resolved.parts[..s_idx]
            .iter()
            .rev()
            .find(|anc| anc.level < spec.level)
            .is_some_and(|anc| spec_count(&anc.id) == 0);
        if parent_absent && count == 0 {
            continue;
        }
        match spec.presence {
            Presence::Required if count != 1 => faults.push(
                Fault::new(
                    format!(
                        "required slot {:?} appeared {count} time(s) (expected 1)",
                        spec.id
                    ),
                    format!("include slot {:?} exactly once", spec.id),
                )
                .with_place(format!("part:{}", spec.id)),
            ),
            Presence::Optional if count > 1 => faults.push(
                Fault::new(
                    format!(
                        "optional slot {:?} appeared {count} time(s) (expected 0 or 1)",
                        spec.id
                    ),
                    format!("keep at most one instance of optional slot {:?}", spec.id),
                )
                .with_place(format!("part:{}", spec.id)),
            ),
            Presence::OneOrMore if count == 0 => faults.push(
                Fault::new(
                    format!("one-or-more slot {:?} is missing (expected >= 1)", spec.id),
                    format!("include at least one instance of slot {:?}", spec.id),
                )
                .with_place(format!("part:{}", spec.id)),
            ),
            Presence::Required
            | Presence::Optional
            | Presence::OneOrMore
            | Presence::ZeroOrMore => {}
        }
    }

    // Transition placement rules from cdso/form.toml.
    for (idx, p) in doc.parts.iter().enumerate() {
        let Some(tr) = &p.transition else {
            continue;
        };
        if doc.flow == FlowKind::RandomAccess {
            faults.push(
                Fault::new(
                    format!(
                        "random-access part {:?} must omit transition (found {tr:?})",
                        p.id
                    ),
                    "remove transition from parts in random-access outlines",
                )
                .with_place(format!("part:{}", p.id)),
            );
            continue;
        }
        let is_last = idx + 1 == doc.parts.len();
        if is_last {
            faults.push(
                Fault::new(
                    format!("final part {:?} must omit transition (found {tr:?})", p.id),
                    "remove transition on the final part",
                )
                .with_place(format!("part:{}", p.id)),
            );
            continue;
        }
        if doc.flow == FlowKind::Branching && p.level >= 2 {
            let next_level = doc.parts[idx + 1].level;
            if next_level < p.level {
                faults.push(
                    Fault::new(
                        format!("branch end {:?} must omit transition (found {tr:?})", p.id),
                        "remove transition at the end of a branching drill-down",
                    )
                    .with_place(format!("part:{}", p.id)),
                );
            }
        }
    }

    if faults.is_empty() {
        Finding::Pass
    } else {
        Finding::Faults(faults)
    }
}
