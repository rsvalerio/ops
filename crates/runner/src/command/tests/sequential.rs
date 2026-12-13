//! Tests for sequential plan execution.

use super::*;

/// Under `Deny`, an escaping spec cwd is refused at spawn time; guards the
/// policy being threaded through every layer.
#[tokio::test]
async fn deny_policy_refuses_escaping_cwd_on_hook_path() {
    let mut commands = HashMap::new();
    let spec = exec_spec_with_cwd("true", &[], Some(PathBuf::from("/etc")));
    commands.insert("malicious".to_string(), CommandSpec::Exec(spec));
    let mut runner = test_runner(commands);
    runner.set_cwd_escape_policy(crate::command::CwdEscapePolicy::Deny);

    let results = runner.run_plan(&["malicious".into()], true, &mut |_| {}).await;

    assert_eq!(results.len(), 1);
    assert!(!results[0].success, "Deny must refuse to spawn when cwd escapes the workspace");
    let msg = results[0].message.as_deref().expect("a Deny-refused step carries a message");
    // The refusal names its cause; nothing was spawned.
    assert_eq!(msg, "cannot run `true`: cwd escapes the workspace (policy: deny)");
}

/// Under `WarnAndAllow` the spawn may fail, but not as a cwd-escape refusal.
#[tokio::test]
async fn warn_policy_does_not_refuse_escaping_cwd_on_interactive_path() {
    let mut commands = HashMap::new();
    let spec = exec_spec_with_cwd("true", &[], Some(PathBuf::from("/etc")));
    commands.insert("interactive".to_string(), CommandSpec::Exec(spec));
    let runner = test_runner(commands); // default policy = WarnAndAllow

    let results = runner.run_plan(&["interactive".into()], true, &mut |_| {}).await;

    assert_eq!(results.len(), 1);
    if let Some(msg) = results[0].message.as_deref() {
        assert!(
            !msg.contains("cwd escapes the workspace"),
            "WarnAndAllow must not surface the SEC-14 refusal, got: {msg}"
        );
    }
}

#[tokio::test]
async fn run_plan_unknown_command_emits_failure() {
    let runner = test_runner(HashMap::new());
    let mut events = Vec::new();
    let results = runner.run_plan(&["nonexistent".into()], true, &mut |e| events.push(e)).await;
    assert!(!results.iter().all(|r| r.success));
    let failed = events.iter().find(|e| matches!(e, RunnerEvent::StepFailed { .. }));
    assert!(failed.is_some(), "should emit StepFailed for unknown command");
    if let Some(RunnerEvent::StepFailed { id, message, .. }) = failed {
        // Exact text: `contains` would tolerate a wrong or missing id.
        assert_eq!(id.as_str(), "nonexistent", "failed event must carry the id");
        assert_eq!(message, "unknown command: nonexistent", "exact failure message mismatch");
    }
}

#[tokio::test]
async fn run_sequential_composite() {
    let mut commands = HashMap::new();
    commands.insert("a".to_string(), CommandSpec::Exec(echo_cmd("a")));
    commands.insert("b".to_string(), CommandSpec::Exec(echo_cmd("b")));
    commands.insert("both".to_string(), CommandSpec::Composite(composite_cmd(&["a", "b"])));
    let runner = test_runner(commands);
    let mut events = Vec::new();
    let results = runner.run("both", &mut |e| events.push(e)).await.expect("run should not error");
    assert!(results.iter().all(|r| r.success));
    assert_eq!(events.iter().filter(|e| matches!(e, RunnerEvent::StepFinished { .. })).count(), 2);
}

/// Captured output is retained per step for the whole plan, so the bound is
/// `steps × 2 × cap`, even for a sequential plan.
/// Holds the `env_output_cap` lock: `output_byte_cap()` memoizes the env var.
#[tokio::test]
#[serial_test::serial(env_output_cap)]
async fn retained_capture_bytes_scale_with_plan_length() {
    const STEPS: usize = 8;
    let line = "retained";
    let mut commands = HashMap::new();
    let plan: Vec<CommandId> = (0..STEPS)
        .map(|i| {
            let id = format!("step{i}");
            commands.insert(id.clone(), CommandSpec::Exec(echo_cmd(line)));
            CommandId::from(id)
        })
        .collect();
    let runner = test_runner(commands);
    let results = runner.run_plan(&plan, true, &mut |_| {}).await;

    assert_eq!(results.len(), STEPS);
    assert!(results.iter().all(|r| r.success));
    // Saturating forms satisfy `arithmetic_side_effects`, which the
    // `serial_test` expansion surfaces here.
    let retained: usize =
        results.iter().map(|r| r.stdout.len().saturating_add(r.stderr.len())).sum();
    // Every step keeps its own capture: `echo` writes the line plus a
    // newline, and nothing releases it before the plan returns.
    assert_eq!(
        retained,
        STEPS.saturating_mul(line.len().saturating_add(1)),
        "each step must still hold its own capture when the plan returns"
    );
    // ... and the documented plan-length bound holds over it.
    let cap = crate::command::results::output_byte_cap();
    assert!(
        retained <= STEPS.saturating_mul(2).saturating_mul(cap),
        "retention must stay within the documented steps x 2 x cap bound"
    );
}
