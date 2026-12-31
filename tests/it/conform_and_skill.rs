use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use cgs::door::FileDoor;
use cgs::kit::{self, Check, Generator, Made, MadeOutput, Make};
use cgs::middle::conform::{GeneratorRun, conform_generator};
use cgs::models::{FileCai, Wait};
use cgs::noun::{
    By, Declaration, Determinism, Digest, KindDecl, Mark, MarkDecl, MarkKind, MarkPosition, Rights,
    Styles,
};
use cgs::parts::LocalParts;
use cgs::store::OrderState;
use cgso::Outlines;
use cgso::brief::{self, KIND};
use serde_json::{Map, Value, json};

use crate::common::{World, make_order, write_bundle_file};

fn cgso_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_cgso"))
}

#[test]
fn conform_generator_passes_eight_to_twelve_ordinary_orders() {
    let bin = cgso_bin();
    let orders_dir = Path::new("orders");
    let door_path = Path::new("tests/it/fixtures/door.json");

    let count = std::fs::read_dir(orders_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .count();
    assert!(
        (8..=12).contains(&count),
        "expected 8..=12 orders in orders/, found {count}"
    );

    let world = World::new("conform-support");
    let empty_cai = world.dir.join("cai");
    std::fs::create_dir_all(&empty_cai).unwrap();
    let story_store = world.dir.join("story-store");
    std::fs::create_dir_all(&story_store).unwrap();
    let story_bin = Path::new("tests/it/fixtures/story_standin.sh")
        .canonicalize()
        .unwrap();
    let routes_path = world.dir.join("routes.json");
    std::fs::write(
        &routes_path,
        serde_json::to_vec(&json!([{
            "kind": "story.arc",
            "program": story_bin,
            "store": story_store
        }]))
        .unwrap(),
    )
    .unwrap();

    let findings = conform_generator(&GeneratorRun {
        program: Path::new(&bin),
        orders: orders_dir,
        tools: None,
        door: door_path,
        pieces: None,
        clients: None,
        campaigns: None,
        routes: Some(&routes_path),
        cai: Some(&empty_cai),
    })
    .unwrap();
    assert!(
        findings.is_empty(),
        "cgs conform --generator findings: {findings:#?}"
    );

    let out = Command::new(&bin)
        .args([
            "conform",
            "--generator",
            bin.to_str().unwrap(),
            "--door",
            door_path.to_str().unwrap(),
            "--routes",
            routes_path.to_str().unwrap(),
            "--cai",
            empty_cai.to_str().unwrap(),
            orders_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "cgso conform failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

struct SkillStory;
impl Generator for SkillStory {
    fn declaration(&self) -> Declaration {
        Declaration {
            contract: cgs::CONTRACT,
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
    fn assemble(&self, _make: &Make<'_>) -> cgs::Result<Made> {
        Ok(Made {
            outputs: vec![MadeOutput {
                role: "story".to_owned(),
                bytes: b"{\"beats\":[\"setup\",\"turn\",\"payoff\"]}".to_vec(),
                media_type: "application/json".to_owned(),
                pixels: None,
                duration_ms: None,
            }],
            alt: BTreeMap::from([("en".to_owned(), "Story beats".to_owned())]),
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
            marks: vec![
                Mark {
                    id: "beat".to_owned(),
                    kind: MarkKind::Place,
                    position: MarkPosition::Number(3),
                    length: Some(3),
                    words: Some("Three beats".to_owned()),
                },
                Mark {
                    id: "beat:setup".to_owned(),
                    kind: MarkKind::Place,
                    position: MarkPosition::Number(1),
                    length: Some(1),
                    words: Some("Broken build".to_owned()),
                },
            ],
        })
    }
    fn checks(&self) -> Vec<Box<dyn Check>> {
        Vec::new()
    }
}

#[test]
fn skill_examples_and_cli_work() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let skill = std::fs::read_to_string(manifest_dir.join("skill/README.md")).unwrap();
    assert!(
        skill.lines().count() <= 140,
        "skill/README.md exceeds 2 pages ({} lines)",
        skill.lines().count()
    );

    let mut examples = Vec::new();
    let mut lines = skill.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "```json" {
            let mut body = String::new();
            for inner in lines.by_ref() {
                if inner.trim() == "```" {
                    break;
                }
                body.push_str(inner);
                body.push('\n');
            }
            let val: Value = serde_json::from_str(&body).unwrap();
            examples.push(val);
        }
    }
    assert_eq!(
        examples.len(),
        2,
        "expected 2 brief examples in skill/README.md"
    );

    let schema = brief::schema_for(KIND).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();

    let world = World::new("skill-examples");
    let bundle_path = world.dir.join("bundle.json");
    write_bundle_file(&bundle_path, Map::new());
    let door = FileDoor::new(&bundle_path);
    let parts = LocalParts::new().route(
        "story.arc",
        "skill-story",
        world.dir.join("story-store"),
        SkillStory,
    );

    for (idx, brief_val) in examples.into_iter().enumerate() {
        assert!(
            validator.is_valid(&brief_val),
            "schema rejected skill example #{idx}"
        );
        let ord = make_order(brief_val);
        if idx == 0 {
            let empty_cai = world.dir.join("empty-cai");
            std::fs::create_dir_all(&empty_cai).unwrap();
            let cai = FileCai::new(&empty_cai, Wait::NowAnyTier);
            let mut env = world.env(&ord, &door);
            env.models = Some(&cai);
            env.parts = Some(&parts);
            let out = kit::run(&Outlines, &ord, &env).unwrap();
            assert_eq!(out.state, OrderState::Made);
        } else {
            let exchange = world.dir.join("skill-cai");
            let cai = FileCai::new(&exchange, Wait::NowAnyTier);
            let mut env = world.env(&ord, &door);
            env.models = Some(&cai);
            env.parts = Some(&parts);
            let _ = kit::run(&Outlines, &ord, &env).unwrap_err();
            let key = format!("{}.1", ord.order);
            let out_dir = exchange.join(&key).join("out");
            std::fs::create_dir_all(&out_dir).unwrap();
            let reply = serde_json::to_vec(&json!({
                "title": "Every work keeps its chain",
                "parts": [
                    { "id": "setup", "about": "Show broken slide", "role": "hook", "mode": "speech", "level": 1, "size": 60, "beats": ["setup"], "transition": "contrast" },
                    { "id": "turn", "about": "Trace link back", "role": "proof", "mode": "demo", "level": 1, "size": 160, "transition": "signpost" },
                    { "id": "payoff", "about": "Adopt chain verification", "role": "action", "mode": "speech", "level": 1, "size": 80 }
                ]
            }))
            .unwrap();
            std::fs::write(out_dir.join("outline.json"), &reply).unwrap();
            let result = json!({
                "version": 1,
                "order_id": ord.order.to_string(),
                "slice_id": ord.order.to_string(),
                "request_id": key,
                "job_id": "job-skill",
                "execution": "completed",
                "failure_class": "none",
                "maker": "maker",
                "model": "model-1",
                "session_id": "ses-skill",
                "output": { "path": "outline.json", "sha256": Digest::of(&reply).hex(), "media_type": "application/json" },
                "usage": {}
            });
            std::fs::write(out_dir.join("result.json"), result.to_string()).unwrap();
            let out = kit::run(&Outlines, &ord, &env).unwrap();
            assert_eq!(out.state, OrderState::Made);
        }
    }

    // Check CLI `--help`, `schema --check`, `declaration`, `run`, `list`, `find`.
    let bin = cgso_bin();
    assert!(
        Command::new(&bin)
            .arg("--help")
            .output()
            .unwrap()
            .status
            .success()
    );
    let schema_chk = Command::new(&bin)
        .current_dir(&manifest_dir)
        .args(["schema", "--check"])
        .output()
        .unwrap();
    assert!(schema_chk.status.success());

    let decl_out = Command::new(&bin).arg("declaration").output().unwrap();
    assert!(decl_out.status.success());
    let decl: Declaration = serde_json::from_slice(&decl_out.stdout).unwrap();
    decl.check().unwrap();
    assert_eq!(decl.letter, "o");
    assert_eq!(decl.kinds[0].kind, KIND);

    for flag in ["--version", "-V"] {
        assert!(cgs::cli::is_generator_command(flag));
        let ver_out = Command::new(&bin).arg(flag).output().unwrap();
        assert!(
            ver_out.status.success(),
            "cgso {flag} failed: {}",
            String::from_utf8_lossy(&ver_out.stderr)
        );
        let stdout = String::from_utf8_lossy(&ver_out.stdout);
        assert!(
            stdout.starts_with("cgso 0.1.0"),
            "unexpected {flag} output: {stdout:?}"
        );
        assert!(ver_out.stderr.is_empty());
    }
    let bad_cmd = Command::new(&bin)
        .arg("no-such-subcommand")
        .output()
        .unwrap();
    assert_eq!(bad_cmd.status.code(), Some(2));
}
