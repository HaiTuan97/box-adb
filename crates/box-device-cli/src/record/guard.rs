//! `wait`/`expect` guards for replay steps.
//!
//! A guard is a UI selector polled with a bounded timeout. `wait` runs before
//! the action and prevents it when it times out; `expect`/`expect_gone` run
//! after the action and never retry it.

use std::time::Instant;

use box_ui::UiNode;

pub const DEFAULT_TIMEOUT_MS: u64 = 5_000;
pub const DEFAULT_POLL_MS: u64 = 150;
pub const DEFAULT_SETTLE_MS: u64 = 150;

/// A UI selector for `wait`/`expect`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selector {
    pub id_suffix: Option<String>,
    pub text_contains: Option<String>,
    pub desc_contains: Option<String>,
    pub clickable: Option<bool>,
    pub all: Vec<Selector>,
}

impl Selector {
    pub fn is_empty(&self) -> bool {
        self.id_suffix.is_none()
            && self.text_contains.is_none()
            && self.desc_contains.is_none()
            && self.clickable.is_none()
            && self.all.is_empty()
    }

    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        let object = value.as_object()?;
        let string = |key: &str| {
            object
                .get(key)
                .and_then(serde_json::Value::as_str)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        let selector = Self {
            id_suffix: string("id_suffix"),
            text_contains: string("text_contains"),
            desc_contains: string("desc_contains"),
            clickable: object.get("clickable").and_then(serde_json::Value::as_bool),
            all: object
                .get("all")
                .and_then(serde_json::Value::as_array)
                .map(|items| items.iter().filter_map(Self::from_json).collect())
                .unwrap_or_default(),
        };
        (!selector.is_empty()).then_some(selector)
    }

    pub fn matches(&self, node: &UiNode) -> bool {
        if self.is_empty() {
            return false;
        }
        if let Some(value) = &self.id_suffix
            && !node.resource_id.ends_with(value)
        {
            return false;
        }
        if let Some(value) = &self.text_contains
            && !node.text.to_lowercase().contains(&value.to_lowercase())
        {
            return false;
        }
        if let Some(value) = &self.desc_contains
            && !node.content_desc.to_lowercase().contains(&value.to_lowercase())
        {
            return false;
        }
        if let Some(value) = self.clickable
            && node.clickable != value
        {
            return false;
        }
        self.all.iter().all(|selector| selector.matches(node))
    }

    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if let Some(value) = &self.id_suffix {
            parts.push(format!("id~={value}"));
        }
        if let Some(value) = &self.text_contains {
            parts.push(format!("text~={value:?}"));
        }
        if let Some(value) = &self.desc_contains {
            parts.push(format!("desc~={value:?}"));
        }
        if let Some(value) = self.clickable {
            parts.push(format!("clickable={value}"));
        }
        parts.join(" & ")
    }
}

/// A `wait`/`expect` condition: selector present and/or absent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UiCondition {
    pub ui: Option<Selector>,
    pub ui_absent: Option<Selector>,
}

impl UiCondition {
    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        let object = value.as_object()?;
        let condition = Self {
            ui: object.get("ui").and_then(Selector::from_json),
            ui_absent: object.get("ui_absent").and_then(Selector::from_json),
        };
        (condition.ui.is_some() || condition.ui_absent.is_some()).then_some(condition)
    }

    pub fn matches(&self, nodes: &[UiNode]) -> bool {
        let present = self
            .ui
            .as_ref()
            .is_none_or(|selector| nodes.iter().any(|node| selector.matches(node)));
        let absent = self
            .ui_absent
            .as_ref()
            .is_none_or(|selector| !nodes.iter().any(|node| selector.matches(node)));
        present && absent
    }

    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if let Some(ui) = &self.ui {
            parts.push(format!("ui({ui:?})"));
        }
        if let Some(absent) = &self.ui_absent {
            parts.push(format!("ui_absent({absent:?})"));
        }
        parts.join(" & ")
    }
}

/// What a guarded step actually did.
#[derive(Clone, Copy, Debug, Default)]
pub struct StepOutcome {
    pub polls: usize,
    pub wait_ms: f64,
    pub waited: bool,
    pub expected: bool,
}

/// A failed guarded step, carrying the partial outcome.
#[derive(Clone, Debug)]
pub struct StepFailure {
    pub message: String,
    pub outcome: StepOutcome,
}

impl StepFailure {
    fn new(message: String, outcome: StepOutcome) -> Self {
        Self { message, outcome }
    }
}

impl std::fmt::Display for StepFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for StepFailure {}

fn poll_condition(
    condition: &UiCondition,
    timeout_ms: u64,
    poll_ms: u64,
    ui: &mut dyn FnMut() -> Result<Vec<UiNode>, String>,
    sleep: &mut dyn FnMut(u64),
) -> Result<(usize, bool), String> {
    let poll_ms = poll_ms.max(1);
    let max_polls = (timeout_ms / poll_ms).max(1) as usize;
    for poll in 1..=max_polls {
        let nodes = ui()?;
        if condition.matches(&nodes) {
            return Ok((poll, true));
        }
        if poll < max_polls {
            sleep(poll_ms);
        }
    }
    Ok((max_polls, false))
}

/// Run one step with its guards. The action is never executed when `wait`
/// times out; a failed `expect` is reported without retrying the action.
pub fn run_step_guarded(
    step: &crate::record::ActionStep,
    ui: &mut dyn FnMut() -> Result<Vec<UiNode>, String>,
    exec: &mut dyn FnMut(&[String]) -> Result<(), String>,
    sleep: &mut dyn FnMut(u64),
) -> Result<StepOutcome, StepFailure> {
    let mut outcome = StepOutcome::default();
    if let Some(wait) = &step.wait {
        let started = Instant::now();
        let (polls, ok) = poll_condition(wait, step.timeout_ms, step.poll_ms, ui, sleep)
            .map_err(|error| StepFailure::new(error, outcome))?;
        outcome.polls += polls;
        outcome.wait_ms += started.elapsed().as_secs_f64() * 1000.0;
        outcome.waited = true;
        if !ok {
            return Err(StepFailure::new(
                format!("wait timed out after {} ms: {}", step.timeout_ms, wait.label()),
                outcome,
            ));
        }
    }
    exec(&step.argv).map_err(|error| StepFailure::new(error, outcome))?;
    if step.expect.is_some() && step.settle_ms > 0 {
        sleep(step.settle_ms);
    }
    if let Some(expect) = &step.expect {
        let started = Instant::now();
        let (polls, ok) = poll_condition(expect, step.timeout_ms, step.poll_ms, ui, sleep)
            .map_err(|error| StepFailure::new(error, outcome))?;
        outcome.polls += polls;
        outcome.wait_ms += started.elapsed().as_secs_f64() * 1000.0;
        outcome.expected = true;
        if !ok {
            return Err(StepFailure::new(
                format!("expect failed after {} ms: {}", step.timeout_ms, expect.label()),
                outcome,
            ));
        }
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use box_ui::Rect;

    fn node(id: &str, text: &str, desc: &str, clickable: bool, bounds: [i32; 4]) -> UiNode {
        UiNode {
            resource_id: id.to_owned(),
            text: text.to_owned(),
            content_desc: desc.to_owned(),
            class_name: String::new(),
            clickable,
            enabled: true,
            bounds: Some(Rect {
                left: bounds[0],
                top: bounds[1],
                right: bounds[2],
                bottom: bounds[3],
            }),
        }
    }

    fn text_selector(text: &str) -> Selector {
        Selector {
            text_contains: Some(text.to_owned()),
            ..Default::default()
        }
    }

    fn condition(ui: Option<Selector>, ui_absent: Option<Selector>) -> UiCondition {
        UiCondition { ui, ui_absent }
    }

    fn step(wait: Option<UiCondition>, expect: Option<UiCondition>) -> crate::record::ActionStep {
        crate::record::ActionStep {
            argv: vec!["tap".to_owned()],
            wait,
            expect,
            timeout_ms: 300,
            poll_ms: 100,
            settle_ms: 0,
            ..Default::default()
        }
    }

    #[test]
    fn selector_matches_variants() {
        let node = node("pkg:id/composer", "What's new?", "compose", true, [0, 0, 10, 10]);
        assert!(
            Selector {
                id_suffix: Some("composer".to_owned()),
                ..Default::default()
            }
            .matches(&node)
        );
        assert!(text_selector("what's").matches(&node));
        assert!(
            Selector {
                desc_contains: Some("COMPOSE".to_owned()),
                ..Default::default()
            }
            .matches(&node)
        );
        assert!(
            Selector {
                clickable: Some(true),
                ..Default::default()
            }
            .matches(&node)
        );
        assert!(!Selector::default().matches(&node));
    }

    #[test]
    fn wait_polls_until_present_then_executes() {
        let step = step(Some(condition(Some(text_selector("Ready")), None)), None);
        let mut snapshots = vec![
            Vec::new(),
            Vec::new(),
            vec![node("", "Ready", "", true, [0, 0, 10, 10])],
        ]
        .into_iter();
        let mut ui = || Ok(snapshots.next().unwrap_or_default());
        let mut executed = 0;
        let mut exec = |_: &[String]| {
            executed += 1;
            Ok(())
        };
        let mut sleep = |_: u64| {};
        let outcome = run_step_guarded(&step, &mut ui, &mut exec, &mut sleep).unwrap();
        assert_eq!(outcome.polls, 3);
        assert_eq!(executed, 1);
        assert!(outcome.waited);
    }

    #[test]
    fn wait_timeout_never_executes_the_action() {
        let step = step(Some(condition(Some(text_selector("Never")), None)), None);
        let mut ui = || Ok(Vec::new());
        let mut executed = 0;
        let mut exec = |_: &[String]| {
            executed += 1;
            Ok(())
        };
        let mut sleep = |_: u64| {};
        let failure = run_step_guarded(&step, &mut ui, &mut exec, &mut sleep).unwrap_err();
        assert!(failure.message.starts_with("wait timed out"), "got {failure}");
        assert_eq!(failure.outcome.polls, 3);
        assert_eq!(executed, 0);
    }

    #[test]
    fn expect_failure_is_reported_after_one_action() {
        let step = step(None, Some(condition(Some(text_selector("Done")), None)));
        let mut ui = || Ok(Vec::new());
        let mut executed = 0;
        let mut exec = |_: &[String]| {
            executed += 1;
            Ok(())
        };
        let mut sleep = |_: u64| {};
        let failure = run_step_guarded(&step, &mut ui, &mut exec, &mut sleep).unwrap_err();
        assert!(failure.message.starts_with("expect failed"), "got {failure}");
        assert_eq!(executed, 1, "expect must not retry the action");
    }

    #[test]
    fn ui_absent_condition_inverts_presence() {
        let absent = condition(
            None,
            Some(Selector {
                text_contains: Some("dialog".to_owned()),
                ..Default::default()
            }),
        );
        assert!(absent.matches(&[]));
        assert!(!absent.matches(&[node("", "dialog open", "", false, [0, 0, 1, 1])]));
    }

    #[test]
    fn invalid_guard_json_is_rejected() {
        assert!(UiCondition::from_json(&serde_json::json!({})).is_none());
        assert!(Selector::from_json(&serde_json::json!({})).is_none());
    }
}
