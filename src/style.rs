//! Resolution of `cdso` (`outline`) category entries, words, examples, and the built-in
//! neutral default `cgso-neutral`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use cgs::Result;
use cgs::descriptions::{EntryView, MadeNotFollowed, Uses};
use cgs::door::{ResolvedField, Usual};
pub use cgs_tone::{Tone, ToneSetting};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::brief::{Brief, FlowKind};
use crate::usual;

pub const NEUTRAL_DESCRIPTION: &str = "cgso-neutral";

/// Slot cardinality matching `cdso` `[[part]]` `presence`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Presence {
    Required,
    Optional,
    OneOrMore,
    ZeroOrMore,
}

impl Presence {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "required" => Some(Presence::Required),
            "optional" => Some(Presence::Optional),
            "one-or-more" => Some(Presence::OneOrMore),
            "zero-or-more" => Some(Presence::ZeroOrMore),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Presence::Required => "required",
            Presence::Optional => "optional",
            Presence::OneOrMore => "one-or-more",
            Presence::ZeroOrMore => "zero-or-more",
        }
    }
}

/// One resolved `[[part]]` template from `cdso`.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedPartSpec {
    pub id: String,
    pub about: String,
    pub role: Option<String>,
    pub mode: Option<String>,
    pub part_size: Option<[u64; 2]>,
    pub share: Option<[f64; 2]>,
    pub level: u32,
    pub level_explicit: bool,
    pub transition: Option<String>,
    pub presence: Presence,
    pub presence_explicit: bool,
}

/// One resolved example from `cdso` `examples/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedExample {
    pub level: String,
    pub id: String,
    pub shows: Vec<String>,
    pub like: bool,
    pub note: String,
    pub excerpts: Vec<(String, String)>,
}

/// Example override attached to a specific `cds` field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldExampleOverride {
    pub category: String,
    pub part: Option<String>,
    pub field: String,
    pub level: String,
    pub id: String,
    pub note: String,
}

/// Applicable essence and verbal fields resolved from `cdsb` (`brand`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ResolvedBrand {
    pub description_name: String,
    pub entry_about: Option<String>,
    pub character: Vec<String>,
    pub signature: Option<String>,
    pub never: Vec<String>,
    pub display_name: Option<String>,
    pub slogan: Option<String>,
    pub short_name: Option<String>,
    pub words: Vec<(String, String)>,
    pub examples: Vec<ResolvedExample>,
    pub example_overrides: Vec<FieldExampleOverride>,
}

/// Resolved `cdso` (plus optional `cdsb` and `cdst` via `cgs-tone`) design parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedOutline {
    pub description_name: String,
    pub entry_about: Option<String>,
    pub character: Vec<String>,
    pub signature: Option<String>,
    pub never: Vec<String>,
    pub aim: String,
    pub aim_from_cds: bool,
    pub progression: Option<String>,
    pub progression_from_cds: bool,
    pub flow: FlowKind,
    pub flow_from_cds: bool,
    pub unit: String,
    pub unit_from_cds: bool,
    /// Present only when `cdso` explicitly sets `size` (never invented as a silent default cap).
    pub size: Option<[u64; 2]>,
    pub parts: Vec<ResolvedPartSpec>,
    pub words: Vec<(String, String)>,
    pub examples: Vec<ResolvedExample>,
    pub example_overrides: Vec<FieldExampleOverride>,
    pub brand: Option<ResolvedBrand>,
    pub tone: Tone,
    pub tone_description_name: Option<String>,
    pub tone_entry_about: Option<String>,
    pub tone_words: Vec<(String, String)>,
    pub tone_examples: Vec<ResolvedExample>,
    pub used_fields: BTreeMap<String, Vec<String>>,
    pub not_followed: Vec<MadeNotFollowed>,
}

/// Combined design + brief plan used during assembly and checks.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectivePlan {
    pub description_name: String,
    pub aim: String,
    pub progression: Option<String>,
    pub flow: FlowKind,
    pub unit: String,
    pub has_brief_aim: bool,
    pub has_brief_progression: bool,
    pub has_brief_flow: bool,
    pub has_brief_unit: bool,
    pub has_brief_size: bool,
    pub unit_overridden: bool,
    pub size_dropped_by_unit_override: bool,
    pub part_size_dropped_by_unit_override: bool,
    pub size: Option<[u64; 2]>,
    pub rough: bool,
    pub resolved: ResolvedOutline,
}

fn has_value(field: &ResolvedField) -> bool {
    field.value.as_ref().is_some_and(|v| !v.is_null())
}

fn is_set(field: &ResolvedField) -> bool {
    has_value(field) || field.example.is_some()
}

fn parse_string_list(val: &Value) -> Option<Vec<String>> {
    let arr = val.as_array()?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item.as_str()?.trim();
        if s.is_empty() {
            return None;
        }
        out.push(s.to_owned());
    }
    Some(out)
}

fn parse_nonempty_str(val: &Value) -> Option<String> {
    val.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn parse_u64_range(val: &Value, min_allowed: u64) -> Option<[u64; 2]> {
    if let Some(n) = val.as_u64() {
        return (n >= min_allowed).then_some([n, n]);
    }
    let arr = val.as_array()?;
    if arr.len() != 2 {
        return None;
    }
    let a = arr[0].as_u64()?;
    let b = arr[1].as_u64()?;
    (a >= min_allowed && a <= b).then_some([a, b])
}

fn parse_share_range(val: &Value) -> Option<[f64; 2]> {
    let num = |v: &Value| v.as_f64().filter(|x| x.is_finite());
    if let Some(n) = num(val) {
        return (0.0..=100.0).contains(&n).then_some([n, n]);
    }
    let arr = val.as_array()?;
    if arr.len() != 2 {
        return None;
    }
    let a = num(&arr[0])?;
    let b = num(&arr[1])?;
    (a >= 0.0 && b <= 100.0 && a <= b).then_some([a, b])
}

fn parse_flow(raw: &str) -> Option<FlowKind> {
    match raw {
        "linear" => Some(FlowKind::Linear),
        "branching" => Some(FlowKind::Branching),
        "random-access" => Some(FlowKind::RandomAccess),
        _ => None,
    }
}

fn mark_used(used: &mut Vec<String>, field_id: &str) {
    if !used.iter().any(|x| x == field_id) {
        used.push(field_id.to_owned());
    }
}

fn followed_tone_fields() -> &'static BTreeSet<String> {
    static FIELDS: OnceLock<BTreeSet<String>> = OnceLock::new();
    FIELDS.get_or_init(|| {
        Uses::from_toml(crate::generator::USES_TOML)
            .expect("valid USES_TOML")
            .category
            .get("tone")
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    })
}

fn push_unfollowed(
    not_followed: &mut Vec<MadeNotFollowed>,
    category: &str,
    field: &str,
    val: &Value,
    reason: impl Into<String>,
) {
    if !not_followed
        .iter()
        .any(|nf| nf.category == category && nf.field == field)
    {
        not_followed.push(MadeNotFollowed {
            category: category.to_owned(),
            field: field.to_owned(),
            value: val.clone(),
            reason: reason.into(),
        });
    }
}

fn collect_examples(entry: &EntryView) -> Vec<ResolvedExample> {
    let mut examples = Vec::new();
    for ex in &entry.examples {
        let mut excerpts = Vec::new();
        for file in &ex.files {
            if let Ok(bytes) = file.read()
                && let Ok(text) = String::from_utf8(bytes)
                && !text.trim().is_empty()
            {
                excerpts.push((file.path.clone(), text.trim().to_owned()));
            }
        }
        // Without a note or an excerpt only the id would be printed, which the model cannot
        // look up.
        if ex.note.trim().is_empty() && excerpts.is_empty() {
            continue;
        }
        examples.push(ResolvedExample {
            level: ex.level.clone(),
            id: ex.id.clone(),
            shows: ex.shows.clone(),
            like: ex.like,
            note: ex.note.clone(),
            excerpts,
        });
    }
    examples
}

fn collect_words(entry: &EntryView) -> Vec<(String, String)> {
    entry
        .words
        .iter()
        .filter(|w| !w.text.trim().is_empty())
        .map(|w| (w.level.clone(), w.text.trim().to_owned()))
        .collect()
}

fn record_example_override(
    overrides: &mut Vec<FieldExampleOverride>,
    category: &str,
    part: Option<&str>,
    field: &ResolvedField,
) {
    if let Some(ex) = &field.example {
        overrides.push(FieldExampleOverride {
            category: category.to_owned(),
            part: part.map(str::to_owned),
            field: field.id.clone(),
            level: ex.level.clone(),
            id: ex.id.clone(),
            note: ex.note.clone(),
        });
    }
}

const OUTLINE_TOP_FIELDS: &[&str] = &[
    "character",
    "signature",
    "never",
    "aim",
    "progression",
    "flow",
    "unit",
    "size",
];

const OUTLINE_PART_FIELDS: &[&str] = &[
    "role",
    "mode",
    "part-size",
    "share",
    "level",
    "transition",
    "presence",
];

fn resolve_brand(
    entry: &EntryView,
    used_fields: &mut BTreeMap<String, Vec<String>>,
    not_followed: &mut Vec<MadeNotFollowed>,
) -> ResolvedBrand {
    let mut brand = ResolvedBrand {
        description_name: entry.resolved.clone(),
        entry_about: (!entry.about.trim().is_empty()).then(|| entry.about.clone()),
        words: collect_words(entry),
        examples: collect_examples(entry),
        ..ResolvedBrand::default()
    };
    let mut used = Vec::new();
    for field in &entry.fields {
        if !is_set(field) {
            continue;
        }
        let id = field.id.as_str();
        let followed = matches!(
            id,
            "character" | "signature" | "never" | "display-name" | "slogan" | "short-name"
        );
        if !followed {
            continue;
        }
        if field.example.is_some() {
            record_example_override(&mut brand.example_overrides, "brand", None, field);
            mark_used(&mut used, id);
            continue;
        }
        let Some(val) = field.value.as_ref().filter(|v| !v.is_null()) else {
            continue;
        };
        match id {
            "character" => match parse_string_list(val) {
                Some(list) if !list.is_empty() => {
                    brand.character = list;
                    mark_used(&mut used, id);
                }
                _ => push_unfollowed(
                    not_followed,
                    "brand",
                    id,
                    val,
                    "character must be a non-empty list of strings",
                ),
            },
            "signature" => match parse_nonempty_str(val) {
                Some(sig) => {
                    brand.signature = Some(sig);
                    mark_used(&mut used, id);
                }
                None => push_unfollowed(
                    not_followed,
                    "brand",
                    id,
                    val,
                    "signature must be a non-empty string",
                ),
            },
            "never" => match parse_string_list(val) {
                Some(list) => {
                    brand.never = list;
                    mark_used(&mut used, id);
                }
                None => push_unfollowed(
                    not_followed,
                    "brand",
                    id,
                    val,
                    "never must be a list of non-empty strings",
                ),
            },
            "display-name" => match parse_nonempty_str(val) {
                Some(s) => {
                    brand.display_name = Some(s);
                    mark_used(&mut used, id);
                }
                None => push_unfollowed(
                    not_followed,
                    "brand",
                    id,
                    val,
                    "display-name must be a non-empty string",
                ),
            },
            "slogan" => match parse_nonempty_str(val) {
                Some(s) => {
                    brand.slogan = Some(s);
                    mark_used(&mut used, id);
                }
                None => push_unfollowed(
                    not_followed,
                    "brand",
                    id,
                    val,
                    "slogan must be a non-empty string",
                ),
            },
            "short-name" => match parse_nonempty_str(val) {
                Some(s) => {
                    brand.short_name = Some(s);
                    mark_used(&mut used, id);
                }
                None => push_unfollowed(
                    not_followed,
                    "brand",
                    id,
                    val,
                    "short-name must be a non-empty string",
                ),
            },
            _ => {}
        }
    }
    used.retain(|f| {
        !not_followed
            .iter()
            .any(|nf| nf.category == "brand" && nf.field == *f)
    });
    if !used.is_empty() {
        used_fields.insert("brand".to_owned(), used);
    }
    brand
}

fn resolve_tone(
    entry: &EntryView,
    used_fields: &mut BTreeMap<String, Vec<String>>,
    not_followed: &mut Vec<MadeNotFollowed>,
    order_language: Option<&str>,
) -> Tone {
    let allowed = followed_tone_fields();
    let inputs = entry
        .fields
        .iter()
        .filter(|f| allowed.contains(&f.id))
        .map(|f| cgs_tone::FieldInput {
            id: &f.id,
            value: f.value.as_ref(),
            example: f.example.as_ref().map(|ex| cgs_tone::ExampleWordsRef {
                id: &ex.id,
                level: &ex.level,
                note: &ex.note,
            }),
        });
    let mut read = Tone::read(inputs);
    for nf in read.not_followed {
        push_unfollowed(not_followed, "tone", &nf.field, &nf.value, nf.reason);
    }
    if let Some(ord) = order_language
        && let Some(tag_setting) = &read.tone.language_tag
    {
        let overrides = match tag_setting {
            ToneSetting::Value(tag) => !ord.eq_ignore_ascii_case(tag),
            ToneSetting::Example(_) => true,
        };
        if overrides {
            read.tone.language_tag = None;
            read.used_fields.retain(|u| u != "language-tag");
            let val = entry
                .field("language-tag")
                .and_then(|f| {
                    f.value
                        .clone()
                        .or_else(|| f.example.as_ref().map(|ex| json!({ "example": ex.id })))
                })
                .unwrap_or(Value::Null);
            push_unfollowed(
                not_followed,
                "tone",
                "language-tag",
                &val,
                format!("overridden by order.language ({ord})"),
            );
        }
    }
    if !read.used_fields.is_empty() {
        used_fields.insert("tone".to_owned(), read.used_fields);
    }
    read.tone
}

impl ResolvedOutline {
    /// Where an order starts that nobody described, from this generator's own copy.
    pub fn neutral() -> Self {
        Self::from_usual(usual::copy())
    }

    /// Where every order starts: what `cds` calls usual, read by the code that reads a described
    /// entry, first from this generator's copy and then from the door's answer.
    pub fn from_usual(door: &Usual) -> Self {
        let mut read = Self::empty();
        for usual in [usual::copy(), door] {
            let entries = [("outline".to_owned(), usual.entry("outline"))].into();
            read = Self::read(read.clone(), &entries, None).unwrap_or(read);
        }
        // Nobody asked for any of it, so nothing of it is followed or comes from an entry.
        Self {
            aim: read.aim,
            progression: read.progression,
            flow: read.flow,
            unit: read.unit,
            size: read.size,
            ..Self::empty()
        }
    }

    /// Before anything is read. The values only fill the type.
    fn empty() -> Self {
        ResolvedOutline {
            description_name: NEUTRAL_DESCRIPTION.to_owned(),
            entry_about: None,
            character: Vec::new(),
            signature: None,
            never: Vec::new(),
            aim: String::new(),
            aim_from_cds: false,
            progression: None,
            progression_from_cds: false,
            flow: FlowKind::Linear,
            flow_from_cds: false,
            unit: String::new(),
            unit_from_cds: false,
            size: None,
            parts: Vec::new(),
            words: Vec::new(),
            examples: Vec::new(),
            example_overrides: Vec::new(),
            brand: None,
            tone: Tone::default(),
            tone_description_name: None,
            tone_entry_about: None,
            tone_words: Vec::new(),
            tone_examples: Vec::new(),
            used_fields: BTreeMap::new(),
            not_followed: Vec::new(),
        }
    }

    /// Returns the explicit `tone.language-tag` string if set as a value (not an example override).
    pub fn tone_language_tag(&self) -> Option<&str> {
        self.tone
            .language_tag
            .as_ref()
            .and_then(|s| s.as_value())
            .map(String::as_str)
    }

    /// Resolves `Make::entries` (`outline`, plus optional `brand` and `tone`) into
    /// `ResolvedOutline`.
    pub fn from_entries(entries: &BTreeMap<String, EntryView>) -> Result<Self> {
        Self::from_entries_with_language(entries, None)
    }

    /// Resolves `Make::entries` (`outline`, plus optional `brand` and `tone`) taking an optional
    /// order-level language override into account.
    pub fn from_entries_with_language(
        entries: &BTreeMap<String, EntryView>,
        order_language: Option<&str>,
    ) -> Result<Self> {
        Self::from_entries_with_usual(entries, order_language, usual::copy())
    }

    /// The same, from what the door says counts when nobody says anything.
    pub fn from_entries_with_usual(
        entries: &BTreeMap<String, EntryView>,
        order_language: Option<&str>,
        usual: &Usual,
    ) -> Result<Self> {
        Self::read(Self::from_usual(usual), entries, order_language)
    }

    /// Takes over what these entries say; what they leave open stays as it is.
    fn read(
        mut out: Self,
        entries: &BTreeMap<String, EntryView>,
        order_language: Option<&str>,
    ) -> Result<Self> {
        if let Some(entry) = entries.get("outline") {
            out.description_name = entry.resolved.clone();
            out.entry_about = (!entry.about.trim().is_empty()).then(|| entry.about.clone());
            let mut used = Vec::new();

            for field in &entry.fields {
                if !is_set(field) {
                    continue;
                }
                let id = field.id.as_str();
                if field.example.is_some() && OUTLINE_TOP_FIELDS.contains(&id) {
                    record_example_override(&mut out.example_overrides, "outline", None, field);
                    mark_used(&mut used, id);
                    continue;
                }
                let Some(val) = field.value.as_ref().filter(|v| !v.is_null()) else {
                    continue;
                };
                match id {
                    "character" => match parse_string_list(val) {
                        Some(list) if !list.is_empty() => {
                            out.character = list;
                            mark_used(&mut used, "character");
                        }
                        _ => push_unfollowed(
                            &mut out.not_followed,
                            "outline",
                            "character",
                            val,
                            "character must be a non-empty list of strings",
                        ),
                    },
                    "signature" => match parse_nonempty_str(val) {
                        Some(sig) => {
                            out.signature = Some(sig);
                            mark_used(&mut used, "signature");
                        }
                        None => push_unfollowed(
                            &mut out.not_followed,
                            "outline",
                            "signature",
                            val,
                            "signature must be a non-empty string",
                        ),
                    },
                    "never" => match parse_string_list(val) {
                        Some(list) => {
                            out.never = list;
                            mark_used(&mut used, "never");
                        }
                        None => push_unfollowed(
                            &mut out.not_followed,
                            "outline",
                            "never",
                            val,
                            "never must be a list of non-empty strings",
                        ),
                    },
                    "aim" => match parse_nonempty_str(val) {
                        Some(aim) => {
                            out.aim = aim;
                            out.aim_from_cds = true;
                            mark_used(&mut used, "aim");
                        }
                        None => push_unfollowed(
                            &mut out.not_followed,
                            "outline",
                            "aim",
                            val,
                            "aim must be a non-empty string",
                        ),
                    },
                    "progression" => match parse_nonempty_str(val) {
                        Some(prog) => {
                            out.progression = Some(prog);
                            out.progression_from_cds = true;
                            mark_used(&mut used, "progression");
                        }
                        None => push_unfollowed(
                            &mut out.not_followed,
                            "outline",
                            "progression",
                            val,
                            "progression must be a non-empty string",
                        ),
                    },
                    "flow" => match val.as_str().and_then(parse_flow) {
                        Some(flow) => {
                            out.flow = flow;
                            out.flow_from_cds = true;
                            mark_used(&mut used, "flow");
                        }
                        None => push_unfollowed(
                            &mut out.not_followed,
                            "outline",
                            "flow",
                            val,
                            "flow must be linear, branching, or random-access",
                        ),
                    },
                    "unit" => match parse_nonempty_str(val) {
                        Some(unit) => {
                            out.unit = unit;
                            out.unit_from_cds = true;
                            mark_used(&mut used, "unit");
                        }
                        None => push_unfollowed(
                            &mut out.not_followed,
                            "outline",
                            "unit",
                            val,
                            "unit must be a non-empty string",
                        ),
                    },
                    "size" => match parse_u64_range(val, 1) {
                        Some(range) => {
                            out.size = Some(range);
                            mark_used(&mut used, "size");
                        }
                        None => push_unfollowed(
                            &mut out.not_followed,
                            "outline",
                            "size",
                            val,
                            "size must be [min, max] with 1 <= min <= max",
                        ),
                    },
                    _ => {}
                }
            }

            if out.flow == FlowKind::RandomAccess && !out.progression_from_cds {
                out.progression = None;
            }

            for part in &entry.parts {
                let mut spec = ResolvedPartSpec {
                    id: part.id.clone(),
                    about: part.about.clone(),
                    role: None,
                    mode: None,
                    part_size: None,
                    share: None,
                    level: 1,
                    level_explicit: false,
                    transition: None,
                    presence: Presence::Required,
                    presence_explicit: false,
                };
                for field in &part.fields {
                    if !is_set(field) {
                        continue;
                    }
                    let id = field.id.as_str();
                    if field.example.is_some() && OUTLINE_PART_FIELDS.contains(&id) {
                        record_example_override(
                            &mut out.example_overrides,
                            "outline",
                            Some(&part.id),
                            field,
                        );
                        mark_used(&mut used, id);
                        continue;
                    }
                    let Some(val) = field.value.as_ref().filter(|v| !v.is_null()) else {
                        continue;
                    };
                    match id {
                        "role" => match parse_nonempty_str(val) {
                            Some(role) => {
                                spec.role = Some(role);
                                mark_used(&mut used, "role");
                            }
                            None => push_unfollowed(
                                &mut out.not_followed,
                                "outline",
                                "role",
                                val,
                                "role must be a non-empty string",
                            ),
                        },
                        "mode" => match parse_nonempty_str(val) {
                            Some(mode) => {
                                spec.mode = Some(mode);
                                mark_used(&mut used, "mode");
                            }
                            None => push_unfollowed(
                                &mut out.not_followed,
                                "outline",
                                "mode",
                                val,
                                "mode must be a non-empty string",
                            ),
                        },
                        "part-size" => match parse_u64_range(val, 0) {
                            Some(range) => {
                                spec.part_size = Some(range);
                                mark_used(&mut used, "part-size");
                            }
                            None => push_unfollowed(
                                &mut out.not_followed,
                                "outline",
                                "part-size",
                                val,
                                "part-size must be [min, max] with 0 <= min <= max",
                            ),
                        },
                        "share" => match parse_share_range(val) {
                            Some(range) => {
                                spec.share = Some(range);
                                mark_used(&mut used, "share");
                            }
                            None => push_unfollowed(
                                &mut out.not_followed,
                                "outline",
                                "share",
                                val,
                                "share must be [min, max] in 0..=100",
                            ),
                        },
                        "level" => match val
                            .as_u64()
                            .and_then(|n| u32::try_from(n).ok())
                            .filter(|&n| n >= 1)
                        {
                            Some(lvl) => {
                                spec.level = lvl;
                                spec.level_explicit = true;
                                mark_used(&mut used, "level");
                            }
                            None => push_unfollowed(
                                &mut out.not_followed,
                                "outline",
                                "level",
                                val,
                                "level must be a whole number >= 1",
                            ),
                        },
                        "transition" => match parse_nonempty_str(val) {
                            Some(tr) => {
                                spec.transition = Some(tr);
                                mark_used(&mut used, "transition");
                            }
                            None => push_unfollowed(
                                &mut out.not_followed,
                                "outline",
                                "transition",
                                val,
                                "transition must be a non-empty string",
                            ),
                        },
                        "presence" => match val.as_str().and_then(Presence::parse) {
                            Some(p) => {
                                spec.presence = p;
                                spec.presence_explicit = true;
                                mark_used(&mut used, "presence");
                            }
                            None => push_unfollowed(
                                &mut out.not_followed,
                                "outline",
                                "presence",
                                val,
                                "presence must be required, optional, one-or-more, or zero-or-more",
                            ),
                        },
                        _ => {}
                    }
                }
                out.parts.push(spec);
            }

            out.words = collect_words(entry);
            out.examples = collect_examples(entry);

            used.retain(|f| {
                !out.not_followed
                    .iter()
                    .any(|nf| nf.category == "outline" && nf.field == *f)
            });
            if !used.is_empty() {
                out.used_fields.insert("outline".to_owned(), used);
            }
        }

        if let Some(brand_entry) = entries.get("brand") {
            out.brand = Some(resolve_brand(
                brand_entry,
                &mut out.used_fields,
                &mut out.not_followed,
            ));
        }
        if let Some(tone_entry) = entries.get("tone") {
            out.tone_description_name = Some(tone_entry.resolved.clone());
            out.tone_entry_about =
                (!tone_entry.about.trim().is_empty()).then(|| tone_entry.about.clone());
            out.tone_words = collect_words(tone_entry);
            out.tone_examples = collect_examples(tone_entry);
            out.tone = resolve_tone(
                tone_entry,
                &mut out.used_fields,
                &mut out.not_followed,
                order_language,
            );
        }
        Ok(out)
    }

    /// Combines the resolved entries with single-work overrides from `Brief`.
    pub fn into_plan(mut self, brief: &Brief, rough: bool) -> EffectivePlan {
        let flow = brief.flow.unwrap_or(self.flow);
        let aim = brief.aim.clone().unwrap_or_else(|| self.aim.clone());
        let progression = brief.progression.clone().or_else(|| {
            if flow == FlowKind::RandomAccess && !self.progression_from_cds {
                None
            } else {
                self.progression.clone()
            }
        });
        let unit = brief.unit.clone().unwrap_or_else(|| self.unit.clone());
        let unit_overridden =
            self.unit_from_cds && brief.unit.as_deref().is_some_and(|u| u != self.unit);
        let mut size_dropped_by_unit_override = false;
        let mut part_size_dropped_by_unit_override = false;
        if unit_overridden {
            let mut raw_part_sizes = Vec::new();
            for spec in &mut self.parts {
                if let Some(range) = spec.part_size.take() {
                    raw_part_sizes.push(serde_json::json!({ "part": spec.id, "part-size": range }));
                }
            }
            if !raw_part_sizes.is_empty() {
                part_size_dropped_by_unit_override = true;
                if let Some(used) = self.used_fields.get_mut("outline") {
                    used.retain(|f| f != "part-size");
                    if used.is_empty() {
                        self.used_fields.remove("outline");
                    }
                }
                let val = if raw_part_sizes.len() == 1 {
                    raw_part_sizes.into_iter().next().expect("len 1")
                } else {
                    Value::Array(raw_part_sizes)
                };
                push_unfollowed(
                    &mut self.not_followed,
                    "outline",
                    "part-size",
                    &val,
                    format!("brief.unit ({unit}) overrides cdso unit ({})", self.unit),
                );
            }
            if brief.size.is_none()
                && let Some(raw_size) = self.size.take()
            {
                size_dropped_by_unit_override = true;
                if let Some(used) = self.used_fields.get_mut("outline") {
                    used.retain(|f| f != "size");
                    if used.is_empty() {
                        self.used_fields.remove("outline");
                    }
                }
                push_unfollowed(
                    &mut self.not_followed,
                    "outline",
                    "size",
                    &serde_json::json!(raw_size),
                    format!(
                        "brief.unit ({unit}) overrides cdso unit ({}) without brief.size",
                        self.unit
                    ),
                );
            }
        }
        let size = brief.size.map(|s| s.as_range()).or(self.size);
        EffectivePlan {
            description_name: self.description_name.clone(),
            aim,
            progression,
            flow,
            unit,
            has_brief_aim: brief.aim.is_some(),
            has_brief_progression: brief.progression.is_some(),
            has_brief_flow: brief.flow.is_some(),
            has_brief_unit: brief.unit.is_some(),
            has_brief_size: brief.size.is_some(),
            unit_overridden,
            size_dropped_by_unit_override,
            part_size_dropped_by_unit_override,
            size,
            rough,
            resolved: self,
        }
    }
}

impl EffectivePlan {
    /// Clears a followed field (for example, when excluded by `ModelProfile::cannot` or limits)
    /// from `used_fields`, example overrides, and resolved settings.
    pub fn clear_followed_field(&mut self, category: &str, field: &str) {
        if let Some(fields) = self.resolved.used_fields.get_mut(category) {
            fields.retain(|f| f != field);
            if fields.is_empty() {
                self.resolved.used_fields.remove(category);
            }
        }
        self.resolved
            .example_overrides
            .retain(|ov| !(ov.category == category && ov.field == field));
        match category {
            "brand" => {
                if let Some(b) = &mut self.resolved.brand {
                    b.example_overrides
                        .retain(|ov| !(ov.category == category && ov.field == field));
                    match field {
                        "character" => b.character.clear(),
                        "signature" => b.signature = None,
                        "never" => b.never.clear(),
                        "display-name" => b.display_name = None,
                        "slogan" => b.slogan = None,
                        "short-name" => b.short_name = None,
                        _ => {}
                    }
                }
            }
            "tone" => match field {
                "character" => self.resolved.tone.character = None,
                "signature" => self.resolved.tone.signature = None,
                "never" => self.resolved.tone.never = None,
                "formality" => self.resolved.tone.formality = None,
                "warmth" => self.resolved.tone.warmth = None,
                "enthusiasm" => self.resolved.tone.enthusiasm = None,
                "respect" => self.resolved.tone.respect = None,
                "directness" => self.resolved.tone.directness = None,
                "certainty" => self.resolved.tone.certainty = None,
                "speaker" => self.resolved.tone.speaker = None,
                "reader" => self.resolved.tone.reader = None,
                "address-form" => self.resolved.tone.address_form = None,
                "language-tag" => self.resolved.tone.language_tag = None,
                "written-for" => self.resolved.tone.written_for = None,
                "sentence-structure" => self.resolved.tone.sentence_structure = None,
                "grammatical-voice" => self.resolved.tone.grammatical_voice = None,
                "tense" => self.resolved.tone.tense = None,
                "vocabulary" => self.resolved.tone.vocabulary = None,
                "concreteness" => self.resolved.tone.concreteness = None,
                "figurative-language" => self.resolved.tone.figurative_language = None,
                "prefer-words" => self.resolved.tone.prefer_words = None,
                "heading-case" => self.resolved.tone.heading_case = None,
                "list-use" => self.resolved.tone.list_use = None,
                _ => {}
            },
            "outline" => match field {
                "character" => self.resolved.character.clear(),
                "signature" => self.resolved.signature = None,
                "never" => self.resolved.never.clear(),
                "aim" => {
                    self.resolved.aim_from_cds = false;
                    self.resolved.aim = "explain".to_owned();
                    if !self.has_brief_aim {
                        self.aim = "explain".to_owned();
                    }
                }
                "progression" => {
                    self.resolved.progression_from_cds = false;
                    self.resolved.progression = None;
                    if !self.has_brief_progression {
                        self.progression = if self.flow == FlowKind::RandomAccess {
                            None
                        } else {
                            Some("answer-first".to_owned())
                        };
                    }
                }
                "flow" => {
                    self.resolved.flow_from_cds = false;
                    self.resolved.flow = FlowKind::Linear;
                    if !self.has_brief_flow {
                        self.flow = FlowKind::Linear;
                        if !self.has_brief_progression && !self.resolved.progression_from_cds {
                            self.progression = Some("answer-first".to_owned());
                        }
                    }
                }
                "unit" => {
                    self.resolved.unit_from_cds = false;
                    self.resolved.unit = "words".to_owned();
                    if !self.has_brief_unit {
                        self.unit = "words".to_owned();
                    }
                }
                "size" => {
                    self.resolved.size = None;
                    if !self.has_brief_size {
                        self.size = None;
                    }
                }
                "role" => {
                    for spec in &mut self.resolved.parts {
                        spec.role = None;
                    }
                }
                "mode" => {
                    for spec in &mut self.resolved.parts {
                        spec.mode = None;
                    }
                }
                "part-size" => {
                    for spec in &mut self.resolved.parts {
                        spec.part_size = None;
                    }
                }
                "share" => {
                    for spec in &mut self.resolved.parts {
                        spec.share = None;
                    }
                }
                "level" => {
                    for spec in &mut self.resolved.parts {
                        spec.level = 1;
                        spec.level_explicit = false;
                    }
                }
                "transition" => {
                    for spec in &mut self.resolved.parts {
                        spec.transition = None;
                    }
                }
                "presence" => {
                    for spec in &mut self.resolved.parts {
                        spec.presence = Presence::Required;
                        spec.presence_explicit = false;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}
