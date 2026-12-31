use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};

use cgs::door::FileDoor;
use cgs::kit::{self, Check, Generator, Made, MadeOutput, Make};
use cgs::models::{ModelAnswer, ModelRequest, Models};
use cgs::noun::{
    By, Declaration, Determinism, KindDecl, Mark, MarkDecl, MarkKind, MarkPosition, RedoOn, Rights,
    Styles,
};
use cgs::parts::LocalParts;
use cgs::spend::StoreApprovals;
use cgs::store::{OrderState, Store, VersionQuery};
use cgs::{CONTRACT, Code, Result};
use cgso::Outlines;
use cgso::outline::OutlineDoc;
use serde_json::{Map, json};

use crate::common::{World, default_rights, make_order, write_bundle_file};

struct PanickingModels;
impl Models for PanickingModels {
    fn exchange(&self) -> String {
        "never-called".to_owned()
    }
    fn as_sync(&self) -> Option<&(dyn Models + Send + Sync)> {
        Some(self)
    }
    fn call(&self, _request: &ModelRequest) -> Result<Option<ModelAnswer>> {
        panic!("Models::call must not be called when brief.written is set");
    }
}

#[test]
fn written_by_caller_asks_no_model_runs_same_checks_and_records_caller() {
    let world = World::new("written-caller");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);

    let order = make_order(json!({
        "topic": "Caller-written outline",
        "aim": "explain",
        "progression": "answer-first",
        "flow": "linear",
        "unit": "words",
        "size": [300, 450],
        "written": {
            "title": "Caller-written outline",
            "parts": [
                { "id": "lead", "about": "Lead with conclusion.", "role": "claim", "mode": "text", "level": 1, "size": 100, "transition": "signpost" },
                { "id": "proof", "about": "Supporting measurements.", "role": "proof", "mode": "table", "level": 1, "size": 250 }
            ]
        },
        "rights": default_rights()
    }));

    let out = world
        .run_with(&order, &door, Some(&PanickingModels))
        .unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);

    let info = world
        .store
        .info(out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    assert_eq!(info.outputs.len(), 2);
    let chain = world
        .store
        .chain_of(info.creation, info.version)
        .unwrap()
        .unwrap();
    let settings = chain
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Make {
                by,
                prompt,
                settings,
                ..
            } => {
                assert_eq!(by.as_ref(), &By::CALLER);
                assert!(prompt.is_none());
                Some(settings)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(settings.get("written"), Some(&json!(true)));
    assert_eq!(settings.get("writtenBy"), Some(&json!("caller")));

    // Same checks fail when written violates size budget.
    let bad = make_order(json!({
        "topic": "Bad caller-written size",
        "unit": "words",
        "size": [300, 450],
        "written": {
            "title": "Too short",
            "parts": [
                { "id": "only", "about": "Too small", "level": 1, "size": 50 }
            ]
        },
        "rights": default_rights()
    }));
    let bad_out = world.run_with(&bad, &door, Some(&PanickingModels)).unwrap();
    assert_eq!(bad_out.state, OrderState::Abandoned);
    assert!(
        bad_out
            .reasons
            .iter()
            .any(|r| r.code == cgs::reason::ReasonCode::Size)
    );

    // Combining written with a named model is refused.
    let mut mixed = order;
    mixed.order = cgs::noun::OrderId::mint().unwrap();
    mixed.work = None;
    mixed.model = Some("some-model".to_owned());
    mixed.approval = Some(world.grant_approval(mixed.order, "0.50", Some("some-model")));
    let approvals = StoreApprovals(&world.store);
    let mut env = world.env(&mixed, &door);
    env.approvals = &approvals;
    env.models = Some(&PanickingModels);
    assert_eq!(
        kit::run(&Outlines, &mixed, &env).unwrap_err().code,
        Code::Invalid
    );
}

/// Stand-in `story.arc` generator emitting `story` output and `beat` marks.
struct StoryStandIn {
    revision: AtomicU32,
}

impl Generator for StoryStandIn {
    fn declaration(&self) -> Declaration {
        Declaration {
            contract: CONTRACT,
            letter: "s".to_owned(),
            version: "0.1.0".to_owned(),
            kinds: vec![KindDecl {
                kind: "story.arc".to_owned(),
                brief: json!({ "type": "object" }),
                styles: Styles::none(),
                presets: BTreeMap::new(),
                determinism: Determinism::Repeatable,
                needs: Vec::new(),
                marks: vec![MarkDecl::new("beat", MarkKind::Place)],
                rough: true,
            }],
            checks: Vec::new(),
        }
    }

    fn corrects_itself(&self) -> bool {
        false
    }

    fn assemble(&self, make: &Make<'_>) -> Result<Made> {
        let rev = self.revision.load(Ordering::Relaxed);
        let rough_tag = if make.order.rough {
            "rough"
        } else {
            "finished"
        };
        let topic = make
            .order
            .brief
            .get("premise")
            .or_else(|| make.order.brief.get("topic"))
            .and_then(|v| v.as_str())
            .unwrap_or("story");
        let story_json = json!({
            "contract": 1,
            "topic": topic,
            "revision": rev,
            "mode": rough_tag,
            "beats": ["inciting", "turn", "resolution"]
        });
        let marks = vec![
            Mark {
                id: "beat".to_owned(),
                kind: MarkKind::Place,
                position: MarkPosition::Number(3),
                length: Some(3),
                words: Some(format!("{topic} ({rough_tag} r{rev})")),
            },
            Mark {
                id: "beat:inciting".to_owned(),
                kind: MarkKind::Place,
                position: MarkPosition::Number(1),
                length: Some(1),
                words: Some(format!("Queue stalls ({rough_tag} r{rev})")),
            },
            Mark {
                id: "beat:turn".to_owned(),
                kind: MarkKind::Place,
                position: MarkPosition::Number(2),
                length: Some(1),
                words: Some("Cache key mismatch spotted".to_owned()),
            },
            Mark {
                id: "beat:resolution".to_owned(),
                kind: MarkKind::Place,
                position: MarkPosition::Number(3),
                length: Some(1),
                words: Some("Zero-miss rollout lands".to_owned()),
            },
        ];
        Ok(Made {
            outputs: vec![MadeOutput {
                role: "story".to_owned(),
                bytes: serde_json::to_vec(&story_json).unwrap(),
                media_type: "application/json".to_owned(),
                pixels: None,
                duration_ms: None,
            }],
            alt: BTreeMap::from([("en".to_owned(), format!("Story {topic}"))]),
            captions: Vec::new(),
            language: Some("en".to_owned()),
            rights: Rights {
                holder: "House".to_owned(),
                license: "CC-BY-4.0".to_owned(),
                territories: vec!["001".to_owned()],
                audience: "general".to_owned(),
                third_party: Vec::new(),
            },
            people: Vec::new(),
            settings: Map::new(),
            prompt: None,
            seed: None,
            by: By::CODE,
            used_fields: BTreeMap::new(),
            not_followed: Vec::new(),
            adjustments: Vec::new(),
            check_results: Vec::new(),
            marks,
        })
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        Vec::new()
    }
}

#[test]
fn story_arc_part_contracting_rough_whole_and_scoped_redo() {
    let world = World::new("parts-story");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);
    let story_store = world.dir.join("story-store");
    let story_rev = std::sync::Arc::new(StoryStandIn {
        revision: AtomicU32::new(1),
    });

    struct SharedStory(std::sync::Arc<StoryStandIn>);
    impl Generator for SharedStory {
        fn declaration(&self) -> Declaration {
            self.0.declaration()
        }
        fn assemble(&self, make: &Make<'_>) -> Result<Made> {
            self.0.assemble(make)
        }
        fn checks(&self) -> Vec<Box<dyn Check>> {
            self.0.checks()
        }
        fn corrects_itself(&self) -> bool {
            self.0.corrects_itself()
        }
    }

    let parts = LocalParts::new().route(
        "story.arc",
        "story-standin",
        &story_store,
        SharedStory(std::sync::Arc::clone(&story_rev)),
    );

    // 1. Rough whole with rough story part.
    let mut rough_order = make_order(json!({
        "topic": "Story-driven keynote outline",
        "unit": "seconds",
        "size": [150, 210],
        "story": { "topic": "Tracing a bad slide", "rough": true },
        "written": {
            "title": "Every work keeps its chain",
            "parts": [
                { "id": "inciting", "about": "Show stalled release.", "role": "hook", "mode": "speech", "level": 1, "size": 45, "beats": ["inciting"], "transition": "contrast" },
                { "id": "turn", "about": "Trace link back to description.", "role": "proof", "mode": "demo", "level": 1, "size": 90, "beats": ["turn"], "transition": "signpost" },
                { "id": "close", "about": "Adopt chain checks.", "role": "action", "mode": "speech", "level": 1, "size": 45, "beats": ["resolution"] }
            ]
        },
        "rights": default_rights()
    }));
    rough_order.rough = true;
    rough_order.work = Some("keynote-outline".to_owned());

    let mut env = world.env(&rough_order, &door);
    env.parts = Some(&parts);
    env.models = Some(&PanickingModels);
    let rough_out = kit::run(&Outlines, &rough_order, &env).unwrap();
    assert_eq!(rough_out.state, OrderState::Made);
    assert!(rough_out.rough);
    let v1 = rough_out.creations[0];
    let chain1 = world
        .store
        .chain_of(v1.creation, v1.version)
        .unwrap()
        .unwrap();
    assert_eq!(chain1.works_used.len(), 1);
    assert_eq!(chain1.works_used[0].role.as_deref(), Some("story"));
    let story_v1 = chain1.works_used[0].version_id;
    let doc1: OutlineDoc = serde_json::from_slice(
        &world
            .store
            .read_blob(&chain1.outputs[0].digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        doc1.story.as_ref().unwrap().beats,
        vec!["inciting", "turn", "resolution"]
    );

    // 2. Exchange rough story part for finished story (`revises` + `part: "story"`).
    story_rev.revision.store(2, Ordering::Relaxed);
    let mut finish_order = make_order(json!({
        "topic": "Story-driven keynote outline",
        "unit": "seconds",
        "size": [150, 210],
        "story": { "topic": "Tracing a bad slide", "rough": false },
        "written": {
            "title": "Every work keeps its chain",
            "parts": [
                { "id": "inciting", "about": "Show stalled release.", "role": "hook", "mode": "speech", "level": 1, "size": 45, "beats": ["inciting"], "transition": "contrast" },
                { "id": "turn", "about": "Trace link back to description.", "role": "proof", "mode": "demo", "level": 1, "size": 90, "beats": ["turn"], "transition": "signpost" },
                { "id": "close", "about": "Adopt chain checks.", "role": "action", "mode": "speech", "level": 1, "size": 45, "beats": ["resolution"] }
            ]
        },
        "rights": default_rights()
    }));
    finish_order.rough = false;
    finish_order.revises = Some(v1);
    finish_order.part = Some("story".to_owned());

    let mut env2 = world.env(&finish_order, &door);
    env2.parts = Some(&parts);
    env2.models = Some(&PanickingModels);
    let fin_out = kit::run(&Outlines, &finish_order, &env2).unwrap();
    assert_eq!(fin_out.state, OrderState::Made);
    assert!(!fin_out.rough);
    let v2 = fin_out.creations[0];
    let chain2 = world
        .store
        .chain_of(v2.creation, v2.version)
        .unwrap()
        .unwrap();
    let story_v2 = chain2.works_used[0].version_id;
    assert_ne!(story_v1, story_v2, "story part must have been exchanged");

    // 3. Revise parent size via `redo: { descriptions: ["outline.size"] }` -> story stays byte-for-byte identical.
    story_rev.revision.store(3, Ordering::Relaxed);
    let mut redo_order = finish_order.clone();
    redo_order.order = cgs::noun::OrderId::mint().unwrap();
    redo_order.revises = Some(v2);
    redo_order.part = None;
    redo_order.redo = Some(RedoOn {
        parts: Vec::new(),
        marks: Vec::new(),
        descriptions: vec!["outline.size".to_owned()],
    });
    redo_order
        .brief
        .insert("size".to_owned(), json!([180, 220]));

    let mut env3 = world.env(&redo_order, &door);
    env3.parts = Some(&parts);
    env3.models = Some(&PanickingModels);
    let redo_out = kit::run(&Outlines, &redo_order, &env3).unwrap();
    assert_eq!(redo_out.state, OrderState::Made);
    let v3 = redo_out.creations[0];
    let chain3 = world
        .store
        .chain_of(v3.creation, v3.version)
        .unwrap()
        .unwrap();
    assert_eq!(
        chain3.works_used[0].version_id, story_v2,
        "unrelated outline redo must keep story part byte-for-byte"
    );
}

#[test]
fn local_failures_prevent_spending_on_story_arc_and_story_entry_contracts_arc() {
    use cgso::brief::Brief;
    use cgso::outline::{parse_text_draft, to_markdown};
    use cgso::style::ResolvedOutline;
    use std::sync::atomic::AtomicBool;

    let world = World::new("spend-order-and-story");
    let bundle_path = world.dir.join("bundle.json");
    let mut entries = Map::new();
    entries.insert(
        "story".to_owned(),
        json!({
            "piece": "cdss",
            "commit": "8".repeat(40),
            "digest": cgs::noun::Digest::of(b"cdss-hero").as_str(),
            "asked": "hero-arc",
            "resolved": "hero-arc",
            "about": "Three-act turnaround arc.",
            "state": "agreed",
            "fields": [],
            "parts": [],
            "words": [],
            "examples": []
        }),
    );
    write_bundle_file(&bundle_path, entries);
    let door = FileDoor::new(&bundle_path);

    // Part stub that flips `called` if ever invoked.
    struct SpyStory {
        called: std::sync::Arc<AtomicBool>,
        last_words: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    }
    impl Generator for SpyStory {
        fn declaration(&self) -> Declaration {
            StoryStandIn {
                revision: AtomicU32::new(1),
            }
            .declaration()
        }
        fn assemble(&self, make: &Make<'_>) -> Result<Made> {
            self.called.store(true, Ordering::Relaxed);
            *self.last_words.lock().unwrap() = make.order.words.clone();
            // Also assert cgss brief alignment (title + premise + rights, no topic).
            assert!(make.order.brief.contains_key("title"));
            assert!(make.order.brief.contains_key("premise"));
            assert!(!make.order.brief.contains_key("topic"));
            StoryStandIn {
                revision: AtomicU32::new(1),
            }
            .assemble(make)
        }
        fn checks(&self) -> Vec<Box<dyn Check>> {
            Vec::new()
        }
        fn corrects_itself(&self) -> bool {
            false
        }
    }

    let spy_called = std::sync::Arc::new(AtomicBool::new(false));
    let spy_words = std::sync::Arc::new(std::sync::Mutex::new(None));
    let spy_parts = LocalParts::new().route(
        "story.arc",
        "spy-story",
        world.dir.join("spy-store"),
        SpyStory {
            called: std::sync::Arc::clone(&spy_called),
            last_words: std::sync::Arc::clone(&spy_words),
        },
    );

    // 1. written + named model + story -> fails locally BEFORE calling story.arc!
    let mut bad_mix = make_order(json!({
        "topic": "Spend guard test",
        "story": { "topic": "Should not run" },
        "written": {
            "title": "X",
            "parts": [{ "id": "a", "about": "A", "level": 1, "size": 50 }]
        },
        "rights": default_rights()
    }));
    bad_mix.model = Some("some-model".to_owned());
    bad_mix.approval = Some(world.grant_approval(bad_mix.order, "0.50", Some("some-model")));
    let approvals = StoreApprovals(&world.store);
    let mut env = world.env(&bad_mix, &door);
    env.approvals = &approvals;
    env.models = Some(&PanickingModels);
    env.parts = Some(&spy_parts);
    assert_eq!(
        kit::run(&Outlines, &bad_mix, &env).unwrap_err().code,
        Code::Invalid
    );
    assert!(!spy_called.load(Ordering::Relaxed));

    // 2. malformed written + story -> fails locally BEFORE calling story.arc!
    let bad_written = make_order(json!({
        "topic": "Spend guard test 2",
        "story": { "topic": "Should not run" },
        "written": "",
        "rights": default_rights()
    }));
    let mut env2 = world.env(&bad_written, &door);
    env2.models = Some(&PanickingModels);
    env2.parts = Some(&spy_parts);
    assert_eq!(
        kit::run(&Outlines, &bad_written, &env2).unwrap_err().code,
        Code::Invalid
    );
    assert!(!spy_called.load(Ordering::Relaxed));

    // 3. missing make.models + story -> fails locally BEFORE calling story.arc!
    let no_models = make_order(json!({
        "topic": "Spend guard test 3",
        "story": { "topic": "Should not run" },
        "rights": default_rights()
    }));
    let mut env3 = world.env(&no_models, &door);
    env3.parts = Some(&spy_parts);
    assert_eq!(
        kit::run(&Outlines, &no_models, &env3).unwrap_err().code,
        Code::Unavailable
    );
    assert!(!spy_called.load(Ordering::Relaxed));

    // 3b. Finished order (`rough: false`) with `brief.story.rough: Some(true)` is refused locally
    // before contracting story.arc or calling models.
    spy_called.store(false, Ordering::Relaxed);
    let finished_rough_story = make_order(json!({
        "topic": "Finished order requesting rough story",
        "story": { "topic": "Rough part forbidden here", "rough": true },
        "rights": default_rights()
    }));
    let mut env3b = world.env(&finished_rough_story, &door);
    env3b.models = Some(&PanickingModels);
    env3b.parts = Some(&spy_parts);
    let err3b = kit::run(&Outlines, &finished_rough_story, &env3b).unwrap_err();
    assert_eq!(err3b.code, Code::Invalid);
    assert!(err3b.reason.contains("rough"), "{}", err3b.reason);
    assert!(!spy_called.load(Ordering::Relaxed));

    // 3c. Model sheet `cannot: ["seed"]` with `brief.story` + `seed` refuses BEFORE calling story.arc!
    spy_called.store(false, Ordering::Relaxed);
    struct NoSeedProfiles;
    impl cgs::models::Profiles for NoSeedProfiles {
        fn sheets(
            &self,
            kind: &str,
            _model: Option<&str>,
        ) -> cgs::Result<Vec<cgs::models::ModelProfile>> {
            if kind != "text-generation" {
                return Ok(Vec::new());
            }
            Ok(vec![
                serde_json::from_value(json!({
                    "model": "no-seed",
                    "reader": "text",
                    "offered": true,
                    "revision": "1",
                    "rules": [],
                    "cannot": ["seed"]
                }))
                .unwrap(),
            ])
        }
    }
    let seeded_with_story = make_order(json!({
        "topic": "Pre-story profile refusal",
        "seed": 42,
        "story": { "topic": "Should not run" },
        "rights": default_rights()
    }));
    let mut env3c = world.env(&seeded_with_story, &door);
    let empty_ex = world.dir.join("empty-cai-3c");
    std::fs::create_dir_all(&empty_ex).unwrap();
    let cai_3c = cgs::models::FileCai::new(&empty_ex, cgs::models::Wait::NowAnyTier);
    env3c.models = Some(&cai_3c);
    env3c.parts = Some(&spy_parts);
    env3c.profiles = Some(&NoSeedProfiles);
    assert_eq!(
        kit::run(&Outlines, &seeded_with_story, &env3c)
            .unwrap_err()
            .code,
        Code::Invalid
    );
    assert!(!spy_called.load(Ordering::Relaxed));

    // 4. `order.entries["story"]` without `brief.story` or `inputs["story"]` contracts `story.arc`
    // and forwards `order.words` to the contracted `story.arc` order.
    let mut entry_story = make_order(json!({
        "topic": "Story from order.entries",
        "written": {
            "title": "Story from entries",
            "parts": [
                { "id": "open", "about": "Opening.", "level": 1, "size": 40 }
            ]
        },
        "rights": default_rights()
    }));
    entry_story.words = Some("Set the story in winter.".to_owned());
    entry_story
        .entries
        .insert("story".to_owned(), "hero-arc".to_owned());
    let mut env4 = world.env(&entry_story, &door);
    env4.parts = Some(&spy_parts);
    env4.models = Some(&PanickingModels);
    let out4 = kit::run(&Outlines, &entry_story, &env4).unwrap();
    assert_eq!(out4.state, OrderState::Made);
    assert!(
        spy_called.load(Ordering::Relaxed),
        "expected story.arc to be contracted"
    );
    assert_eq!(
        spy_words.lock().unwrap().as_deref(),
        Some("Set the story in winter.")
    );
    let chain4 = world
        .store
        .chain_of(out4.creations[0].creation, out4.creations[0].version)
        .unwrap()
        .unwrap();
    assert_eq!(chain4.works_used.len(), 1);
    let doc4: OutlineDoc = serde_json::from_slice(
        &world
            .store
            .read_blob(&chain4.outputs[0].digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        doc4.story.as_ref().unwrap().beats,
        vec!["inciting", "turn", "resolution"]
    );

    // 5. Ambiguous `brief.story` + `inputs["story"]` is refused before contracting parts.
    spy_called.store(false, Ordering::Relaxed);
    let seed_story = make_order(json!({
        "topic": "Story artifact",
        "written": {
            "title": "Story artifact",
            "parts": [{ "id": "a", "about": "A", "level": 1, "size": 10 }]
        },
        "rights": default_rights()
    }));
    let seed_out = world.run_with(&seed_story, &door, None).unwrap();
    let mut ambiguous = make_order(json!({
        "topic": "Ambiguous story",
        "story": { "topic": "Conflict" },
        "written": {
            "title": "Ambiguous",
            "parts": [{ "id": "a", "about": "A", "level": 1, "size": 20 }]
        },
        "rights": default_rights()
    }));
    ambiguous.inputs.push(
        serde_json::from_value(json!({
            "role": "story",
            "creation": seed_out.creations[0].creation,
            "version": seed_out.creations[0].version,
        }))
        .unwrap(),
    );
    let mut env5 = world.env(&ambiguous, &door);
    env5.models = Some(&PanickingModels);
    env5.parts = Some(&spy_parts);
    assert_eq!(
        kit::run(&Outlines, &ambiguous, &env5).unwrap_err().code,
        Code::Invalid
    );
    assert!(!spy_called.load(Ordering::Relaxed));

    // 5b. JSON story input extracts beat ids into doc.story.beats cleanly (without contracting story.arc).
    spy_called.store(false, Ordering::Relaxed);
    struct StoryDocGen;
    impl Generator for StoryDocGen {
        fn declaration(&self) -> Declaration {
            StoryStandIn {
                revision: AtomicU32::new(1),
            }
            .declaration()
        }
        fn assemble(&self, _make: &Make<'_>) -> Result<Made> {
            let story_doc = json!({
                "contract": 1,
                "beats": [
                    { "id": "hook-beat", "title": "Cold start", "turn": "Profiler spots lock" },
                    { "id": "turn-beat", "title": "Fix", "turn": "Lock removed" }
                ]
            });
            Ok(Made {
                outputs: vec![MadeOutput {
                    role: "story".to_owned(),
                    bytes: serde_json::to_vec(&story_doc).unwrap(),
                    media_type: "application/json".to_owned(),
                    pixels: None,
                    duration_ms: None,
                }],
                alt: BTreeMap::from([("en".to_owned(), "Story beats doc".to_owned())]),
                captions: Vec::new(),
                language: Some("en".to_owned()),
                rights: Rights {
                    holder: "House".to_owned(),
                    license: "CC-BY-4.0".to_owned(),
                    territories: vec!["001".to_owned()],
                    audience: "general".to_owned(),
                    third_party: Vec::new(),
                },
                people: Vec::new(),
                settings: Map::new(),
                prompt: None,
                seed: None,
                by: By::CODE,
                used_fields: BTreeMap::new(),
                not_followed: Vec::new(),
                adjustments: Vec::new(),
                check_results: Vec::new(),
                marks: vec![Mark {
                    id: "beat".to_owned(),
                    kind: MarkKind::Place,
                    position: MarkPosition::Number(2),
                    length: Some(2),
                    words: Some("2 beats".to_owned()),
                }],
            })
        }
        fn checks(&self) -> Vec<Box<dyn Check>> {
            Vec::new()
        }
        fn corrects_itself(&self) -> bool {
            false
        }
    }
    let mut seed_story_order = make_order(json!({
        "title": "Seed story doc",
        "premise": "Testing JSON beat extraction",
        "rights": default_rights()
    }));
    seed_story_order.kind = "story.arc".to_owned();
    let seed_story_env = world.env(&seed_story_order, &door);
    let seed_story_out = kit::run(&StoryDocGen, &seed_story_order, &seed_story_env).unwrap();

    let mut with_json_story = make_order(json!({
        "topic": "Consume JSON story input",
        "written": {
            "title": "Consume JSON story input",
            "parts": [{ "id": "a", "about": "A", "level": 1, "size": 30 }]
        },
        "rights": default_rights()
    }));
    with_json_story.inputs.push(
        serde_json::from_value(json!({
            "role": "story",
            "creation": seed_story_out.creations[0].creation,
            "version": seed_story_out.creations[0].version,
        }))
        .unwrap(),
    );
    let mut env5b = world.env(&with_json_story, &door);
    env5b.models = Some(&PanickingModels);
    env5b.parts = Some(&spy_parts);
    let out5b = kit::run(&Outlines, &with_json_story, &env5b).unwrap();
    assert_eq!(out5b.state, OrderState::Made);
    assert!(!spy_called.load(Ordering::Relaxed));
    let chain5b = world
        .store
        .chain_of(out5b.creations[0].creation, out5b.creations[0].version)
        .unwrap()
        .unwrap();
    let doc5b: OutlineDoc = serde_json::from_slice(
        &world
            .store
            .read_blob(&chain5b.outputs[0].digest, 0, None)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(
        doc5b.story.as_ref().unwrap().beats,
        vec!["hook-beat", "turn-beat"]
    );

    // 6. Markdown round-trip preserves full pipe-delimited metadata (`role`, `mode`, `share`,
    // `transition`, `presence`, `beats`) and keeps `|` inside `- purpose:` / prose bullets intact;
    // empty Markdown with from_model=true -> Unavailable.
    let brief_map = json!({
        "topic": "Round-trip",
        "rights": default_rights()
    })
    .as_object()
    .unwrap()
    .clone();
    let brief = Brief::from_map(&brief_map).unwrap();
    let plan = ResolvedOutline::neutral().into_plan(&brief, false);
    let rich_doc = OutlineDoc {
        contract: CONTRACT,
        title: "Full round-trip".to_owned(),
        summary: "Tests all part metadata fields.".to_owned(),
        aim: "explain".to_owned(),
        progression: Some("answer-first".to_owned()),
        flow: cgso::brief::FlowKind::Linear,
        unit: "words".to_owned(),
        total_size: 100,
        character: vec!["clear".to_owned()],
        signature: None,
        story: None,
        parts: vec![
            cgso::outline::OutlinePart {
                id: "open".to_owned(),
                about: "Introduce problem cleanly.".to_owned(),
                role: Some("hook".to_owned()),
                mode: Some("text".to_owned()),
                level: 1,
                size: 40,
                share: Some(40.0),
                transition: Some("contrast".to_owned()),
                presence: Some("required".to_owned()),
                slot: None,
                beats: vec!["inciting".to_owned()],
                notes: Vec::new(),
            },
            cgso::outline::OutlinePart {
                id: "close".to_owned(),
                about: "Compare WAL vs rollback.".to_owned(),
                role: Some("action".to_owned()),
                mode: Some("speech".to_owned()),
                level: 1,
                size: 60,
                share: Some(60.0),
                transition: None,
                presence: Some("optional".to_owned()),
                slot: None,
                beats: vec!["turn".to_owned(), "resolution".to_owned()],
                notes: Vec::new(),
            },
        ],
    };
    let md = to_markdown(&rich_doc);
    let parsed = parse_text_draft(&md, &plan, &brief).unwrap();
    assert_eq!(parsed.parts.len(), 2);
    assert_eq!(parsed.parts[0].size, 40);
    assert_eq!(parsed.parts[0].role.as_deref(), Some("hook"));
    assert_eq!(parsed.parts[0].mode.as_deref(), Some("text"));
    assert_eq!(parsed.parts[0].share, Some(40.0));
    assert_eq!(parsed.parts[0].transition.as_deref(), Some("contrast"));
    assert_eq!(parsed.parts[0].presence.as_deref(), Some("required"));
    assert_eq!(parsed.parts[0].beats, vec!["inciting"]);
    assert_eq!(parsed.parts[1].role.as_deref(), Some("action"));
    assert_eq!(parsed.parts[1].presence.as_deref(), Some("optional"));
    assert_eq!(parsed.parts[1].beats, vec!["turn", "resolution"]);

    // `- purpose:` containing `|` must not split into notes.
    let piped_prose = "# Piped\n## cmp (50 words)\n- purpose: Compare WAL | rollback\n";
    let parsed_piped = parse_text_draft(piped_prose, &plan, &brief).unwrap();
    assert_eq!(parsed_piped.parts[0].about, "Compare WAL | rollback");
    assert!(parsed_piped.parts[0].notes.is_empty());

    // Fenced Markdown in brief.written parses as Markdown (not JSON).
    let fenced_md = "```markdown\n# Fenced\n## hook (90 words)\nOpen.\n```";
    let parsed_fenced = parse_text_draft(fenced_md, &plan, &brief).unwrap();
    assert_eq!(parsed_fenced.title, "Fenced");
    assert_eq!(parsed_fenced.parts[0].id, "hook");
    assert_eq!(parsed_fenced.parts[0].size, 90);

    assert_eq!(
        parse_text_draft("# Missing sections\njust prose", &plan, &brief)
            .unwrap_err()
            .code,
        Code::Invalid
    );

    // 7. Brief negative validation catches blank part.role, part.mode, part.beats, duplicate id, and blank story fields.
    for bad_brief in [
        json!({
            "topic": "Bad role",
            "parts": [{ "id": "p", "about": "A", "role": "  " }],
            "rights": default_rights()
        }),
        json!({
            "topic": "Bad mode",
            "parts": [{ "id": "p", "about": "A", "mode": "" }],
            "rights": default_rights()
        }),
        json!({
            "topic": "Bad beat",
            "parts": [{ "id": "p", "about": "A", "beats": [""] }],
            "rights": default_rights()
        }),
        json!({
            "topic": "Dup part",
            "parts": [
                { "id": "dup", "about": "A" },
                { "id": "dup", "about": "B" }
            ],
            "rights": default_rights()
        }),
        json!({
            "topic": "Blank story entry with words",
            "story": { "entry": " ", "words": "keep" },
            "rights": default_rights()
        }),
        json!({
            "topic": "Blank story style with words",
            "story": { "style": "", "words": "keep" },
            "rights": default_rights()
        }),
        json!({
            "topic": "Blank story topic with words",
            "story": { "topic": "\t", "words": "keep" },
            "rights": default_rights()
        }),
    ] {
        let map = bad_brief.as_object().unwrap().clone();
        assert_eq!(Brief::from_map(&map).unwrap_err().code, Code::Invalid);
    }
}
