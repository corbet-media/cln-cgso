use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use cgs::cal::convention::agent::{ApprovalId, Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::door::{Bundle, Door, Query};
use cgs::kit::{Check, Env, Generator, Made, Make, Outcome};
use cgs::models::{
    Execution, ModelAnswer, ModelFile, ModelRequest, Models, check_job_request_contract,
    check_result_contract,
};
use cgs::noun::{
    Amount, Declaration, Determinism, KindDecl, MarkDecl, MarkKind, Money, Order, OrderId, Styles,
};
use cgs::parts::LocalParts;
use cgs::sink::MemorySink;
use cgs::spend::{From as SpendFrom, NewApproval, Said, SaidAs, Source, StoreApprovals, record};
use cgs::store::FsStore;
use cgso::Outlines;
use serde_json::{Map, Value, json};

pub fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn bundle_value(entries: Map<String, Value>) -> Value {
    json!({
        "contract": 1,
        "query": { "kind": "outline.plan" },
        "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
        "layers": [{
            "kind": "own",
            "source": "cdsb",
            "commit": "2222222222222222222222222222222222222222"
        }],
        "pieces": [{
            "piece": "cdsb",
            "commit": "2222222222222222222222222222222222222222"
        }],
        "rules": {},
        "provenance": {},
        "entries": entries
    })
}

pub fn write_bundle_file(path: &Path, entries: Map<String, Value>) {
    std::fs::write(
        path,
        serde_json::to_string_pretty(&bundle_value(entries)).unwrap(),
    )
    .unwrap();
}

pub struct StaticDoor(pub Value);

impl Door for StaticDoor {
    fn bundle(&self, _query: &Query) -> cgs::Result<Bundle> {
        Bundle::from_value(self.0.clone())
    }

    fn as_sync(&self) -> Option<&(dyn Door + Send + Sync)> {
        Some(self)
    }
}

pub struct DummyStory;

impl Generator for DummyStory {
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

    fn assemble(&self, _make: &Make<'_>) -> cgs::Result<Made> {
        unreachable!("dummy story should not run unless brief.story is set")
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        Vec::new()
    }

    fn corrects_itself(&self) -> bool {
        false
    }
}

pub struct World {
    pub dir: PathBuf,
    pub store: FsStore,
    pub sink: MemorySink,
    pub default_parts: LocalParts,
}

impl World {
    pub fn new(label: &str) -> Self {
        let dir = temp_dir(label);
        let store = FsStore::new(dir.join("store"));
        let sink = MemorySink::default();
        let default_parts = LocalParts::new().route(
            "story.arc",
            "dummy-story",
            dir.join("dummy-story-store"),
            DummyStory,
        );
        Self {
            dir,
            store,
            sink,
            default_parts,
        }
    }

    pub fn env<'a>(&'a self, order: &Order, door: &'a dyn Door) -> Env<'a> {
        let context = Context {
            actor: Actor::rule("cgs.o.test"),
            cause: Cause::Outside(
                External::new("test", "order", &order.order.to_string()).unwrap(),
            ),
            run: None,
            key: IdempotencyKey::new(&format!("test/{}", order.order)).unwrap(),
        };
        let mut env = Env::new(&self.store, &self.sink, door, context);
        env.cdsq = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/it/fixtures/cdsq"));
        env.parts = Some(&self.default_parts);
        env
    }

    pub fn run_with(
        &self,
        order: &Order,
        door: &dyn Door,
        models: Option<&dyn Models>,
    ) -> cgs::Result<Outcome> {
        let empty_cai = self.dir.join("default-empty-cai");
        let fallback_cai;
        let models_ref: &dyn Models = match models {
            Some(m) => m,
            None => {
                std::fs::create_dir_all(&empty_cai).unwrap();
                fallback_cai = cgs::models::FileCai::new(&empty_cai, cgs::models::Wait::NowAnyTier);
                &fallback_cai
            }
        };
        let approvals = StoreApprovals(&self.store);
        let mut env = self.env(order, door);
        env.models = Some(models_ref);
        env.approvals = &approvals;
        cgs::kit::run(&Outlines, order, &env)
    }

    pub fn grant_approval(
        &self,
        order_id: OrderId,
        ceiling: &str,
        model: Option<&str>,
    ) -> ApprovalId {
        let words = match model {
            Some(m) => format!("Approved up to {ceiling} USD using model {m}"),
            None => format!("Approved up to {ceiling} USD"),
        };
        let context = Context {
            actor: Actor::rule("cgs.o.test"),
            cause: Cause::Outside(External::new("test", "approve", &order_id.to_string()).unwrap()),
            run: None,
            key: IdempotencyKey::new(&format!("approve/{order_id}")).unwrap(),
        };
        let new = NewApproval {
            from: SpendFrom::Owner(Said {
                words,
                source: Source {
                    session: "test-session".to_owned(),
                    message: OrderId::mint().unwrap().to_string(),
                    form: SaidAs::User,
                    at: cgs::cal::convention::time::Instant::parse("2026-12-29T01:00:00.000Z")
                        .unwrap(),
                },
            }),
            order: Some(order_id),
            ceiling: Money {
                amount: Amount::parse(ceiling).unwrap(),
                currency: "USD".to_owned(),
            },
            model: model.map(str::to_owned),
        };
        record(&self.store, &self.sink, &context, "o", new)
            .unwrap()
            .id
    }
}

pub fn make_order(brief: Value) -> Order {
    serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": cgso::brief::KIND,
        "zone": "private",
        "brief": brief,
        "requestedAt": "2026-12-29T01:00:00.000Z[UTC]"
    }))
    .unwrap()
}

pub fn default_rights() -> Value {
    json!({
        "holder": "House",
        "license": "CC-BY-4.0",
        "territories": ["001"],
        "audience": "general"
    })
}

pub fn assert_holds_caic(name: &str, value: &Value) {
    let res = match name {
        "job-request" => check_job_request_contract(value),
        "result" => check_result_contract(value),
        other => panic!("unknown caic contract kind {other:?}"),
    };
    assert_eq!(res, Ok(()), "{name}: {value}");
}

pub struct FakeTextModel {
    pub replies: Vec<String>,
    pub asked: RefCell<Vec<ModelRequest>>,
}

impl FakeTextModel {
    pub fn new(replies: Vec<String>) -> Self {
        FakeTextModel {
            replies,
            asked: RefCell::default(),
        }
    }
}

impl Models for FakeTextModel {
    fn exchange(&self) -> String {
        "fake".to_owned()
    }

    fn call(&self, request: &ModelRequest) -> cgs::Result<Option<ModelAnswer>> {
        let mut asked = self.asked.borrow_mut();
        assert!(
            asked.len() < self.replies.len(),
            "FakeTextModel ran out of {} canned replies on call #{}:\n{}",
            self.replies.len(),
            asked.len() + 1,
            request.brief
        );
        let text = self.replies[asked.len()].clone();
        asked.push(request.clone());
        Ok(Some(ModelAnswer {
            job_id: format!("job-{}", asked.len()),
            execution: Execution::Completed,
            failure_class: "none".to_owned(),
            retry_after: None,
            maker: Some("maker".to_owned()),
            model: Some("model-1".to_owned()),
            files: vec![ModelFile {
                bytes: text.into_bytes(),
                media_type: Some("application/json".to_owned()),
                width: None,
                height: None,
                duration_ms: None,
                seed: request.seed,
            }],
            usage: Map::new(),
            cost: None,
            execution_reason: None,
        }))
    }
}
