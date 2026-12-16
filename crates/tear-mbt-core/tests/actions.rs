//! Built-in action coverage: offered/chosen totals over explored trials, and tokens unchanged.

#[path = "support/single.rs"]
mod single;

use serde_json::{json, Value};
use single::{choice, mismatch, Did, FakeApp};
use tear_mbt_core::run::{HostError, Opened};
use tear_mbt_core::test::{ChoiceWire, OpenCall, TestInfo};
use tear_mbt_core::{replay_guided, run_guided, ActionWeight, GuidedConfig};

/// The token recorded from the same host, seed and steps before action tallying existed.
const RECORDED_ACTIONS_TOKEN: &str =
    "tpbt1_VFBCVAEDKF0RD4F5daIEAAECAAAAAAAAAgAAAAAAAAIAAAAAAAACAAAAAHtLPDE";

#[derive(Default)]
struct Actions;

impl FakeApp for Actions {
    fn test(&self) -> TestInfo {
        TestInfo {
            id: "actions".to_owned(),
            description: None,
            max_steps: Some(4),
            bug: None,
            services: None,
            hosts: vec!["app".to_owned()],
            concurrency: None,
            allow_pending: None,
            processes: None,
            cover: None,
        }
    }

    fn open(&mut self, _test: &str, _seed: u64, _bug: Option<&str>) -> Result<Opened, HostError> {
        Ok(Opened::default())
    }

    fn choices(&mut self, _now_ns: u64, _calls: &[OpenCall]) -> Result<Vec<ChoiceWire>, HostError> {
        Ok(vec![
            choice(json!({ "kind": "inc" })),
            choice(json!({ "kind": "dec" })),
        ])
    }

    fn act(
        &mut self,
        _action: &Value,
        _schedule: Option<&tear_protocol::Schedule>,
    ) -> Result<Did, HostError> {
        Ok(Did::null())
    }
}

fn base() -> GuidedConfig<'static> {
    GuidedConfig::new()
        .with_test("actions")
        .with_seed(42)
        .with_runs(1)
        .with_max_steps(4)
        .without_shrinking()
}

#[test]
fn explored_actions_are_reported_and_the_recorded_token_is_unchanged() {
    let mut host = single::Adapter::new(Actions);
    let report = run_guided(&mut host, &base());
    assert!(report.is_ok(), "{:?}", report.failure);
    assert_eq!(
        report.last_replay_token.as_deref(),
        Some(RECORDED_ACTIONS_TOKEN),
        "tallying changed the token"
    );
    let inc = report.actions.iter().find(|a| a.tag == "inc").unwrap();
    let dec = report.actions.iter().find(|a| a.tag == "dec").unwrap();
    assert_eq!(inc.offered, 4);
    assert_eq!(dec.offered, 4);
    assert_eq!(inc.chosen + dec.chosen, 4, "{:?}", report.actions);
    assert_eq!(report.actions_dropped, 0);

    // Replay does not count actions.
    let mut replay = single::Adapter::new(Actions);
    let replayed =
        replay_guided(&mut replay, RECORDED_ACTIONS_TOKEN, &base()).expect("a recorded token");
    assert!(replayed.is_ok(), "{:?}", replayed.failure);
    assert!(replayed.actions.is_empty(), "{:?}", replayed.actions);
    assert_eq!(replayed.actions_dropped, 0);
}

#[derive(Default)]
struct FailsAfterThree {
    steps: u32,
}

impl FakeApp for FailsAfterThree {
    fn test(&self) -> TestInfo {
        TestInfo {
            id: "fails-after-three".to_owned(),
            description: None,
            max_steps: Some(5),
            bug: None,
            services: None,
            hosts: vec!["app".to_owned()],
            concurrency: None,
            allow_pending: None,
            processes: None,
            cover: None,
        }
    }

    fn open(&mut self, _test: &str, _seed: u64, _bug: Option<&str>) -> Result<Opened, HostError> {
        self.steps = 0;
        Ok(Opened::default())
    }

    fn choices(&mut self, _now_ns: u64, _calls: &[OpenCall]) -> Result<Vec<ChoiceWire>, HostError> {
        Ok(vec![
            choice(json!({ "kind": "inc" })),
            choice(json!({ "kind": "dec" })),
        ])
    }

    fn act(
        &mut self,
        _action: &Value,
        _schedule: Option<&tear_protocol::Schedule>,
    ) -> Result<Did, HostError> {
        self.steps += 1;
        if self.steps >= 3 {
            return Err(HostError::assertion(mismatch(
                "three-fail",
                &json!({ "ok": true }),
                &json!({ "ok": false }),
            )));
        }
        Ok(Did::null())
    }
}

#[test]
fn failing_explored_trials_count_actions_but_shrink_candidates_do_not() {
    let mut host = single::Adapter::new(FailsAfterThree::default());
    let report = run_guided(
        &mut host,
        &GuidedConfig::new()
            .with_test("fails-after-three")
            .with_seed(7)
            .with_runs(1)
            .with_max_steps(5)
            .with_shrink_config(tear_pbt_core::shrink::ShrinkConfig {
                max_trials: 20,
                max_stalls: 20,
            }),
    );
    let failure = report.failure.expect("the third action fails");
    assert!(
        failure.shrink_trials > 0,
        "shrink candidates ran: {}",
        failure.shrink_trials
    );
    assert_eq!(report.total_steps, 3);
    assert_eq!(report.actions.len(), 2, "{:?}", report.actions);
    for action in &report.actions {
        assert_eq!(action.offered, 3, "{:?}", report.actions);
    }
    let chosen: usize = report.actions.iter().map(|a| a.chosen).sum();
    assert_eq!(chosen, 3, "shrink candidates must not add chosen counts");
}

#[test]
fn a_weight_excluded_action_is_offered_but_never_chosen() {
    let weights = [ActionWeight::new("dec", 0)];
    let mut host = single::Adapter::new(Actions);
    let report = run_guided(
        &mut host,
        &base().with_runs(3).with_action_weights(&weights),
    );
    assert!(report.is_ok(), "{:?}", report.failure);
    let inc = report.actions.iter().find(|a| a.tag == "inc").unwrap();
    let dec = report.actions.iter().find(|a| a.tag == "dec").unwrap();
    assert_eq!((inc.offered, inc.chosen, inc.trials), (12, 12, 3));
    assert_eq!((dec.offered, dec.chosen, dec.trials), (12, 0, 0));
    assert_eq!(report.actions_dropped, 0);
}
