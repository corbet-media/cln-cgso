//! Typed brief definitions, validation, and JSON Schema export for `cgso`.

use cgs::noun::{Money, Rights};
use cgs::{Refusal, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub const KIND: &str = "outline.plan";

/// Audience movement pattern matching `cdso` `flow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum FlowKind {
    Linear,
    Branching,
    RandomAccess,
}

impl FlowKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FlowKind::Linear => "linear",
            FlowKind::Branching => "branching",
            FlowKind::RandomAccess => "random-access",
        }
    }
}

/// Target size as an exact count or `[min, max]` inclusive range in the outline's unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum SizeSpec {
    Exact(u64),
    Range([u64; 2]),
}

impl SizeSpec {
    pub fn as_range(self) -> [u64; 2] {
        match self {
            SizeSpec::Exact(n) => [n, n],
            SizeSpec::Range(r) => r,
        }
    }
}

/// Optional part hint supplied by an order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BriefPartHint {
    pub id: String,
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<SizeSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<String>,
}

/// Story specification contracted out to `story.arc` via `make.parts`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StorySpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<Map<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rough: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Money>,
}

/// One part authored in a structured `written` outline or returned by a model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutlinePartDraft {
    /// Lowercase kebab-case part identifier.
    pub id: String,
    /// Concrete structural purpose of this part.
    pub about: String,
    /// Structural role (hook, context, claim, problem, solution, proof, elaboration, counterpoint, transition, summary, action, reference).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Delivery mode (text, speech, dialogue, demo, visual, table, break).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Nesting depth (>= 1 for top-level spine).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// Budgeted size in the outline's unit.
    pub size: u64,
    /// Percentage share of the spine (or parent under linear flow; 0 for branching drill-downs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
    /// Inline handoff to the next part (omit on final part, branch ends, and random-access).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    /// Slot cardinality (required, optional, one-or-more, zero-or-more).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<String>,
    /// Template slot id when instantiating a repeatable slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    /// Story beat ids covered by this part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<String>,
    /// Supporting notes for this part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// Structured outline authored directly by the caller (or returned by a model).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutlineDraft {
    /// Concise title for the outline.
    pub title: String,
    /// One-sentence summary of the outline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Audience aim (persuade, explain, instruct, inform, reference, showcase).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<String>,
    /// Section ordering strategy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progression: Option<String>,
    /// Audience navigation pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<FlowKind>,
    /// Metering unit (words, seconds, slides, pages).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Ordered list of outline parts.
    pub parts: Vec<OutlinePartDraft>,
}

/// Words filled in by a model for one part of a laid-out skeleton.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartWordsAnswer {
    /// Exact part id from the laid-out skeleton.
    pub id: String,
    /// Concrete purpose and content plan for this part.
    pub about: String,
    /// Story beat ids covered by this part, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<String>,
    /// Optional supporting notes or key points for this part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// Words filled in by a model for a laid-out outline skeleton.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutlineWordsAnswer {
    /// Concise title for the outline.
    pub title: String,
    /// One-sentence summary of the outline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Words for each part of the laid-out skeleton, in order.
    pub parts: Vec<PartWordsAnswer>,
}

/// Words and size filled in by a model for a skeleton part when no size budget was given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartSizedWordsAnswer {
    /// Exact part id from the laid-out skeleton.
    pub id: String,
    /// Concrete purpose and content plan for this part.
    pub about: String,
    /// Integer size of this part in the outline's unit.
    pub size: u64,
    /// Story beat ids covered by this part, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<String>,
    /// Optional supporting notes or key points for this part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// Words and sizes filled in by a model when a laid-out skeleton has no size budget.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutlineSizedWordsAnswer {
    /// Concise title for the outline.
    pub title: String,
    /// One-sentence summary of the outline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Words and sizes for each part of the laid-out skeleton, in order.
    pub parts: Vec<PartSizedWordsAnswer>,
}

/// Caller-supplied outline: either a structured object or a JSON/Markdown string.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum WrittenOutline {
    Structured(OutlineDraft),
    Text(String),
}

/// Explicit copyright and audience declaration required on every brief.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BriefRights {
    pub holder: String,
    pub license: String,
    pub territories: Vec<String>,
    pub audience: String,
}

impl From<BriefRights> for Rights {
    fn from(r: BriefRights) -> Self {
        Rights {
            holder: r.holder,
            license: r.license,
            territories: r.territories,
            audience: r.audience,
            third_party: Vec::new(),
        }
    }
}

/// Order brief for `outline.plan`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Brief {
    pub topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow: Option<FlowKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<SizeSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<BriefPartHint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story: Option<StorySpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<WrittenOutline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    pub rights: BriefRights,
}

fn check_size_spec(label: &str, spec: SizeSpec, faults: &mut Vec<String>) {
    let [min, max] = spec.as_range();
    if min == 0 {
        faults.push(format!("{label}: minimum must be at least 1"));
    }
    if min > max {
        faults.push(format!(
            "{label}: minimum ({min}) exceeds maximum ({max}); set [min, max] with min <= max"
        ));
    }
}

impl Brief {
    /// Deserializes and validates an `outline.plan` brief, collecting all faults at once.
    pub fn from_map(map: &Map<String, Value>) -> Result<Brief> {
        let brief: Brief = serde_json::from_value(Value::Object(map.clone()))
            .map_err(|e| Refusal::invalid(format!("brief: {e}")))?;
        let mut faults = Vec::new();
        if brief.topic.trim().is_empty() {
            faults
                .push("brief.topic: must not be blank (state what the outline is for)".to_owned());
        }
        for (name, val) in [
            ("title", &brief.title),
            ("audience", &brief.audience),
            ("goal", &brief.goal),
            ("aim", &brief.aim),
            ("progression", &brief.progression),
            ("unit", &brief.unit),
            ("alt", &brief.alt),
        ] {
            if val.as_deref().is_some_and(|s| s.trim().is_empty()) {
                faults.push(format!(
                    "brief.{name}: must not be blank (set a value or omit {name})"
                ));
            }
        }
        if let Some(size) = brief.size {
            check_size_spec("brief.size", size, &mut faults);
        }
        for (idx, fact) in brief.facts.iter().enumerate() {
            if fact.trim().is_empty() {
                faults.push(format!("brief.facts[{idx}]: must not be blank"));
            }
        }
        let mut seen_part_ids = BTreeSet::new();
        for (idx, part) in brief.parts.iter().enumerate() {
            let trimmed_id = part.id.trim();
            if trimmed_id.is_empty() {
                faults.push(format!("brief.parts[{idx}].id: must not be blank"));
            } else if !seen_part_ids.insert(trimmed_id.to_owned()) {
                faults.push(format!(
                    "brief.parts[{idx}].id: duplicate part id `{trimmed_id}`"
                ));
            }
            if part.about.trim().is_empty() {
                faults.push(format!("brief.parts[{idx}].about: must not be blank"));
            }
            if part.role.as_deref().is_some_and(|r| r.trim().is_empty()) {
                faults.push(format!("brief.parts[{idx}].role: must not be blank"));
            }
            if part.mode.as_deref().is_some_and(|m| m.trim().is_empty()) {
                faults.push(format!("brief.parts[{idx}].mode: must not be blank"));
            }
            for (b_idx, beat) in part.beats.iter().enumerate() {
                if beat.trim().is_empty() {
                    faults.push(format!(
                        "brief.parts[{idx}].beats[{b_idx}]: must not be blank"
                    ));
                }
            }
            if part.level == Some(0) {
                faults.push(format!("brief.parts[{idx}].level: must be at least 1"));
            }
            if let Some(size) = part.size {
                check_size_spec(&format!("brief.parts[{idx}].size"), size, &mut faults);
            }
        }
        if let Some(story) = &brief.story {
            let has_seed = story.entry.as_deref().is_some_and(|s| !s.trim().is_empty())
                || story.topic.as_deref().is_some_and(|s| !s.trim().is_empty())
                || story.brief.as_ref().is_some_and(|b| !b.is_empty())
                || story.words.as_deref().is_some_and(|s| !s.trim().is_empty());
            if !has_seed {
                faults.push(
                    "brief.story: set at least one of entry, topic, brief, or words".to_owned(),
                );
            }
            for (field, val) in [
                ("entry", &story.entry),
                ("style", &story.style),
                ("topic", &story.topic),
                ("words", &story.words),
            ] {
                if val.as_deref().is_some_and(|s| s.trim().is_empty()) {
                    faults.push(format!("brief.story.{field}: must not be blank"));
                }
            }
        }
        if let Some(WrittenOutline::Text(text)) = &brief.written
            && text.trim().is_empty()
        {
            faults.push(
                "brief.written: must not be blank (provide outline JSON/Markdown or omit written)"
                    .to_owned(),
            );
        }
        if brief.rights.holder.trim().is_empty() {
            faults.push("brief.rights.holder: must not be blank".to_owned());
        }
        if brief.rights.license.trim().is_empty() {
            faults.push(
                "brief.rights.license: must not be blank (set an SPDX expression)".to_owned(),
            );
        }
        if brief.rights.territories.is_empty()
            || brief.rights.territories.iter().any(|t| t.trim().is_empty())
        {
            faults.push(
                "brief.rights.territories: list at least one non-empty territory code (e.g. \"001\")"
                    .to_owned(),
            );
        }
        if brief.rights.audience.trim().is_empty() {
            faults.push("brief.rights.audience: must not be blank".to_owned());
        }
        if faults.is_empty() {
            Ok(brief)
        } else {
            Err(Refusal::invalid(faults.join("; ")))
        }
    }
}

pub fn example_brief() -> Value {
    json!({
        "topic": "How cgso connects cdso outlines and story parts",
        "title": "Outlines that keep their chain",
        "audience": "Engineers building media generators",
        "unit": "words",
        "size": [450, 650],
        "written": {
            "title": "Outlines that keep their chain",
            "summary": "Three-part explainer showing how cdso budgets drive outline parts and marks.",
            "parts": [
                { "id": "hook", "about": "Show why flat text prompts lose part budgets.", "role": "hook", "mode": "text", "level": 1, "size": 90, "transition": "contrast" },
                { "id": "design-flow", "about": "Walk through cdso fields, story parts, and part marks.", "role": "solution", "mode": "text", "level": 1, "size": 320, "transition": "signpost" },
                { "id": "next-step", "about": "Point to cgs conform and the order folder.", "role": "action", "mode": "text", "level": 1, "size": 100 }
            ]
        },
        "rights": {
            "holder": "House",
            "license": "CC-BY-4.0",
            "territories": ["001"],
            "audience": "general"
        }
    })
}

pub fn schema_for(kind: &str) -> Result<Value> {
    if kind != KIND {
        return Err(Refusal::invalid(format!("cgso makes no kind {kind:?}")));
    }
    let mut s = schemars::schema_for!(Brief).to_value();
    if let Some(territories) = s.pointer_mut("/$defs/BriefRights/properties/territories")
        && let Some(obj) = territories.as_object_mut()
    {
        obj.insert("minItems".to_owned(), json!(1));
        if let Some(items) = obj.get_mut("items").and_then(Value::as_object_mut) {
            items.insert("minLength".to_owned(), json!(1));
            items.insert("pattern".to_owned(), json!(r"\S"));
        }
    }
    if let Some(obj) = s.as_object_mut() {
        obj.insert("examples".to_owned(), Value::Array(vec![example_brief()]));
    }
    Ok(s)
}

pub fn schema_files() -> Vec<(&'static str, String)> {
    let s = schema_for(KIND).expect("valid outline.plan schema");
    vec![("outline.plan.brief.json", format!("{s:#}\n"))]
}
