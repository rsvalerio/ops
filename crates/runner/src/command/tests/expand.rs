//! Tests for `expand_to_leaves` and alias resolution.

use super::*;

#[test]
fn expand_to_leaves_single() {
    let runner = runner_with_test_commands();
    let plan = runner.expand_to_leaves("build").expect("build must exist in test config");
    assert_eq!(plan, vec!["build"]);
}

#[test]
fn expand_to_leaves_composite() {
    let runner = runner_with_test_commands();
    let plan = runner.expand_to_leaves("verify").expect("verify must exist in test config");
    assert_eq!(plan, vec!["build", "clippy"]);
}

#[test]
fn expand_to_leaves_unknown() {
    let runner = runner_with_test_commands();
    assert!(matches!(runner.expand_to_leaves("unknown"), Err(ExpandError::Unknown(_))));
}

#[test]
fn resolve_by_alias() {
    let mut commands = HashMap::new();
    let mut spec = exec_spec("cargo", &["build"]);
    spec.aliases = vec!["b".to_string(), "compile".to_string()];
    commands.insert("build".to_string(), CommandSpec::Exec(spec));
    let runner = test_runner(commands);

    assert!(runner.resolve("build").is_some());
    assert!(runner.resolve("b").is_some());
    assert!(runner.resolve("compile").is_some());
    assert!(runner.resolve("unknown").is_none());
}

#[test]
fn register_commands_incremental_alias_merge_preserves_resolution() {
    let mut runner = test_runner(HashMap::new());
    for n in 0..5 {
        let id = format!("cmd_{n}");
        let alias = format!("c{n}");
        let mut spec = exec_spec("echo", &[id.as_str()]);
        spec.aliases = vec![alias];
        runner.register_commands(vec![(id.into(), CommandSpec::Exec(spec))]);
    }
    for n in 0..5 {
        let alias = format!("c{n}");
        let canonical = format!("cmd_{n}");
        assert!(
            runner.resolve(&alias).is_some(),
            "alias `{alias}` registered in an earlier batch must remain resolvable"
        );
        assert!(
            runner.resolve(&canonical).is_some(),
            "canonical id `{canonical}` must remain resolvable"
        );
    }
}

#[test]
fn register_commands_re_registration_prunes_stale_aliases() {
    let mut runner = test_runner(HashMap::new());

    let mut first = exec_spec("echo", &["v1"]);
    first.aliases = vec!["alias_a".to_string()];
    runner.register_commands(vec![("cmd".into(), CommandSpec::Exec(first))]);
    assert!(runner.resolve("alias_a").is_some());

    let mut second = exec_spec("echo", &["v2"]);
    second.aliases = vec!["alias_b".to_string()];
    runner.register_commands(vec![("cmd".into(), CommandSpec::Exec(second))]);

    assert!(runner.resolve("alias_b").is_some(), "new alias on re-registration must resolve");
    assert!(
        runner.resolve("alias_a").is_none(),
        "old alias dropped from the new spec must no longer point at the (now-replaced) command"
    );
}

/// A config alias shadowing an extension alias must leave an audit trail.
#[test]
fn register_commands_warns_on_cross_store_alias_collision_with_config() {
    let mut commands = HashMap::new();
    let mut cfg_spec = exec_spec("echo", &["cfg"]);
    cfg_spec.aliases = vec!["shared".to_string()];
    commands.insert("cfg_cmd".to_string(), CommandSpec::Exec(cfg_spec));
    let mut runner = test_runner(commands);

    let logged = ops_core::test_utils::capture_warn(|| {
        let mut ext_spec = exec_spec("echo", &["ext"]);
        ext_spec.aliases = vec!["shared".to_string()];
        runner.register_commands(vec![("ext_cmd".into(), CommandSpec::Exec(ext_spec))]);
    });

    assert!(
        logged.contains("alias collision")
            && logged.contains("cfg_cmd")
            && logged.contains("ext_cmd"),
        "warn must name both owners on cross-store config-vs-extension collision; got: {logged}"
    );
}

#[test]
fn expand_to_leaves_via_alias() {
    let mut commands = HashMap::new();
    let mut spec = exec_spec("cargo", &["build"]);
    spec.aliases = vec!["b".to_string()];
    commands.insert("build".to_string(), CommandSpec::Exec(spec));
    let runner = test_runner(commands);

    let plan = runner.expand_to_leaves("b").expect("alias must resolve");
    assert_eq!(plan, vec!["build"]);
}

/// Deleting a config command that owns an alias must let the alias fall
/// through to a stack default of the same canonical name.
#[test]
fn orphan_config_alias_falls_through_to_stack_default() {
    use ops_core::config::CommandId;

    let mut commands = HashMap::new();
    let mut spec = exec_spec("cargo", &["build"]);
    spec.aliases = vec!["b".to_string()];
    commands.insert("build".to_string(), CommandSpec::Exec(spec));
    let mut runner = test_runner(commands);

    // Inserted post-construction: `test_runner` detects no stack.
    runner
        .stack_commands
        .insert(CommandId::from("build"), CommandSpec::Exec(exec_spec("echo", &["from-stack"])));

    assert!(runner.resolve("b").is_some());

    // `make_mut` clones the Config, which `data_context` also shares.
    {
        let cfg = Arc::make_mut(&mut runner.config);
        cfg.commands.shift_remove("build");
    }
    // Mirror the alias on the non-config map, as an extension re-declaring it would.
    runner.non_config_alias_map.insert("b".to_string(), "build".to_string());

    assert!(
        runner.resolve("b").is_some(),
        "alias `b` must fall through to the stack default after the config command was deleted"
    );
    assert!(runner.resolve("build").is_some(), "canonical name resolves via the stack store");

    // `expand_to_leaves` drives `canonical_with_spec`, which must agree with `resolve`.
    let plan =
        runner.expand_to_leaves("b").expect("alias must canonicalize via canonical_with_spec");
    assert_eq!(plan, vec!["build"]);
}

/// Builtins and their aliases must resolve so composites can list them.
#[test]
fn builtin_commands_resolve_by_name_and_alias() {
    let runner = test_runner(HashMap::new());
    assert!(runner.resolve("end-of-file-fixer").is_some(), "canonical builtin name must resolve");
    assert!(runner.resolve("eof").is_some(), "alias must resolve");
    assert!(runner.resolve("trailing-whitespace").is_some(), "canonical builtin name must resolve");
    assert!(runner.resolve("tw").is_some(), "alias must resolve");
}

#[test]
fn locate_names_canonical_and_store() {
    let mut commands = HashMap::new();
    let mut spec = exec_spec("cargo", &["build"]);
    spec.aliases = vec!["b".to_string()];
    commands.insert("build".to_string(), CommandSpec::Exec(spec));
    let mut runner = test_runner(commands);
    runner
        .register_commands(vec![("ext-cmd".into(), CommandSpec::Exec(exec_spec("echo", &["x"])))]);

    assert_eq!(runner.locate("build"), Some(("build", CommandSource::Config)));
    assert_eq!(runner.locate("b"), Some(("build", CommandSource::Config)));
    assert_eq!(runner.locate("ext-cmd"), Some(("ext-cmd", CommandSource::Extension)));
    assert_eq!(runner.locate("eof"), Some(("end-of-file-fixer", CommandSource::Builtin)));
    assert_eq!(runner.locate("unknown"), None);
}

#[test]
fn composite_can_reference_builtin_aliases() {
    let mut commands = HashMap::new();
    commands
        .insert("pre-commit".to_string(), CommandSpec::Composite(composite_cmd(&["eof", "tw"])));
    let runner = test_runner(commands);
    let plan = runner
        .expand_to_leaves("pre-commit")
        .expect("composite referencing builtin aliases must expand");
    assert_eq!(plan, vec!["end-of-file-fixer", "trailing-whitespace"]);
}

mod proptest_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn expand_to_leaves_single_exec_returns_self(id in "[a-zA-Z_][a-zA-Z0-9_]{0,10}") {
            let mut commands = HashMap::new();
            commands.insert(
                id.clone(),
                CommandSpec::Exec(exec_spec("cargo", &["build"])),
            );
            let runner = test_runner(commands);
            let result = runner.expand_to_leaves(&id);
            prop_assert!(result.is_ok());
            prop_assert_eq!(result.unwrap(), vec![id]);
        }

        #[test]
        fn expand_to_leaves_composite_flattens(
            name in "grp[a-zA-Z0-9_]{0,5}",
            cmd1 in "a[a-zA-Z0-9_]{0,5}",
            cmd2 in "b[a-zA-Z0-9_]{0,5}"
        ) {
            let mut commands = HashMap::new();
            commands.insert(cmd1.clone(), CommandSpec::Exec(exec_spec("echo", &[&cmd1])));
            commands.insert(cmd2.clone(), CommandSpec::Exec(exec_spec("echo", &[&cmd2])));
            commands.insert(
                name.clone(),
                CommandSpec::Composite(ops_core::config::CompositeCommandSpec::new([
                    cmd1.clone(),
                    cmd2.clone(),
                ])),
            );
            let runner = test_runner(commands);
            let result = runner.expand_to_leaves(&name);
            prop_assert!(result.is_ok());
            let leaves = result.unwrap();
            prop_assert!(leaves.iter().any(|l| l == cmd1.as_str()));
            prop_assert!(leaves.iter().any(|l| l == cmd2.as_str()));
            prop_assert!(!leaves.iter().any(|l| l == name.as_str()));
        }

        #[test]
        fn expand_to_leaves_unknown_returns_none(id in "unknown[a-zA-Z0-9_]{0,8}") {
            let runner = test_runner(HashMap::new());
            let result = runner.expand_to_leaves(&id);
            prop_assert!(matches!(result, Err(ExpandError::Unknown(_))));
        }
    }
}

/// The expanded plan is flat and scheduled as a single unit by its root; a
/// parallel root rejects a nested sequential group it could not honour.
mod schedule_flag_agreement_tests {
    use super::*;

    /// `outer -> inner -> [a, b]` with each composite's `(parallel, fail_fast)`.
    fn nested_runner(outer: (bool, bool), inner: (bool, bool)) -> crate::command::CommandRunner {
        let mut commands = HashMap::new();
        commands.insert("a".to_string(), CommandSpec::Exec(echo_cmd("a")));
        commands.insert("b".to_string(), CommandSpec::Exec(echo_cmd("b")));

        let mut inner_spec = composite_cmd(&["a", "b"]);
        inner_spec.parallel = inner.0;
        inner_spec.fail_fast = inner.1;
        commands.insert("inner".to_string(), CommandSpec::Composite(inner_spec));

        let mut outer_spec = composite_cmd(&["inner"]);
        outer_spec.parallel = outer.0;
        outer_spec.fail_fast = outer.1;
        commands.insert("outer".to_string(), CommandSpec::Composite(outer_spec));

        test_runner(commands)
    }

    #[test]
    fn parallel_child_under_sequential_parent_gets_its_own_stage() {
        let runner = nested_runner((false, true), (true, true));
        let plan =
            runner.expand_to_plan("outer").expect("a sequential root may contain a parallel group");
        match &plan {
            CommandPlan::Sequence { children, fail_fast } => {
                assert!(*fail_fast, "the sequential group defaults to fail-fast");
                assert_eq!(children.len(), 1, "the single entry expands to one child plan");
            }
            other @ CommandPlan::Stage { .. } => {
                panic!("a sequential root must expand to a sequence, got {other:?}")
            }
        }
        assert_eq!(plan.leaf_ids(), vec!["a", "b"]);
        assert!(plan.any_parallel(), "the parallel child schedules its own steps");
        assert!(plan.needs_worker_threads());
    }

    #[test]
    fn sequential_child_under_parallel_parent_is_rejected() {
        let runner = nested_runner((true, true), (false, true));
        let err = runner
            .expand_to_leaves("outer")
            .expect_err("sequential child under parallel parent must be rejected");
        assert!(
            matches!(
                &err,
                ExpandError::ConflictingSchedule {
                    flag: "parallel",
                    root_value: true,
                    conflicting_value: false,
                    ..
                }
            ),
            "unexpected error: {err:?}"
        );
    }

    #[test]
    fn fail_fast_false_child_under_sequential_parent_is_allowed() {
        let runner = nested_runner((false, true), (false, false));
        let plan = runner
            .expand_to_plan("outer")
            .expect("a sequential root may mix fail_fast values across entries");
        assert_eq!(plan.leaf_ids(), vec!["a", "b"]);
        assert!(
            !plan.effective_fail_fast(),
            "a single fail_fast = false makes the tree's effective value false"
        );
    }

    #[test]
    fn fail_fast_disagreement_inside_parallel_stage_is_rejected() {
        let runner = nested_runner((true, true), (true, false));
        let err = runner
            .expand_to_leaves("outer")
            .expect_err("fail_fast disagreement inside one stage must be rejected");
        assert!(
            matches!(
                &err,
                ExpandError::ConflictingSchedule {
                    flag: "fail_fast",
                    root_value: true,
                    conflicting_value: false,
                    ..
                }
            ),
            "unexpected error: {err:?}"
        );
    }

    #[test]
    fn agreeing_nested_composites_still_expand() {
        for flags in [(false, true), (true, true), (true, false), (false, false)] {
            let runner = nested_runner(flags, flags);
            let plan = runner
                .expand_to_leaves("outer")
                .unwrap_or_else(|e| panic!("agreeing tree {flags:?} must expand, got: {e:?}"));
            assert_eq!(plan, vec!["a", "b"], "flags {flags:?}");
        }
    }

    #[test]
    fn parallel_root_stage_matches_the_agreed_declaration() {
        let runner = nested_runner((true, false), (true, false));
        let plan = runner.expand_to_plan("outer").expect("agreeing tree must expand");
        match &plan {
            CommandPlan::Stage { leaf_ids, parallel, fail_fast } => {
                assert_eq!(leaf_ids, &vec!["a", "b"]);
                assert!(parallel);
                assert!(!fail_fast);
            }
            other @ CommandPlan::Sequence { .. } => {
                panic!("a parallel root must flatten to one stage, got {other:?}")
            }
        }
        assert!(!plan.effective_fail_fast());
    }

    #[test]
    fn diamond_revisit_of_agreeing_node_is_not_a_conflict() {
        let mut commands = HashMap::new();
        commands.insert("leaf".to_string(), CommandSpec::Exec(echo_cmd("l")));
        commands.insert("shared".to_string(), CommandSpec::Composite(composite_cmd(&["leaf"])));
        commands.insert("x".to_string(), CommandSpec::Composite(composite_cmd(&["shared"])));
        commands.insert("y".to_string(), CommandSpec::Composite(composite_cmd(&["shared"])));
        commands.insert("root".to_string(), CommandSpec::Composite(composite_cmd(&["x", "y"])));

        let runner = test_runner(commands);
        let plan = runner.expand_to_leaves("root").expect("diamond must expand");
        assert_eq!(plan, vec!["leaf", "leaf"]);
    }

    /// The message is the point of rejecting over a silent winner.
    #[test]
    fn conflict_message_is_actionable() {
        let runner = nested_runner((true, true), (false, true));
        let msg = runner.expand_to_leaves("outer").expect_err("must conflict").to_string();
        for expected in [
            "conflicting `parallel`",
            "`outer`",
            "`inner`",
            "parallel = false",
            "parallel = true",
            "fix:",
        ] {
            assert!(msg.contains(expected), "error message missing {expected:?}, got:\n{msg}");
        }
    }
}

mod nested_composite_tests {
    use super::*;

    #[test]
    fn expand_to_leaves_deeply_nested_composite() {
        let mut commands = HashMap::new();
        commands.insert("leaf1".to_string(), CommandSpec::Exec(echo_cmd("1")));
        commands.insert("leaf2".to_string(), CommandSpec::Exec(echo_cmd("2")));
        commands.insert("leaf3".to_string(), CommandSpec::Exec(echo_cmd("3")));

        commands.insert(
            "level2_a".to_string(),
            CommandSpec::Composite(composite_cmd(&["leaf1", "leaf2"])),
        );
        commands.insert("level2_b".to_string(), CommandSpec::Composite(composite_cmd(&["leaf3"])));
        commands.insert(
            "level3".to_string(),
            CommandSpec::Composite(composite_cmd(&["level2_a", "level2_b"])),
        );

        let runner = test_runner(commands);
        let plan = runner.expand_to_leaves("level3").expect("should resolve");
        assert_eq!(plan, vec!["leaf1", "leaf2", "leaf3"]);
    }

    #[test]
    fn expand_to_leaves_nested_missing_intermediate() {
        let mut commands = HashMap::new();
        commands.insert("leaf".to_string(), CommandSpec::Exec(echo_cmd("1")));
        commands
            .insert("level2".to_string(), CommandSpec::Composite(composite_cmd(&["nonexistent"])));
        commands.insert("level3".to_string(), CommandSpec::Composite(composite_cmd(&["level2"])));

        let runner = test_runner(commands);
        assert!(
            runner.expand_to_leaves("level3").is_err(),
            "missing intermediate command should return None"
        );
    }

    /// Cycle detection must track the active recursion stack, not every visited node.
    #[test]
    fn expand_to_leaves_diamond_composite_succeeds() {
        let mut commands = HashMap::new();
        commands.insert("d_leaf".to_string(), CommandSpec::Exec(echo_cmd("d")));
        commands.insert("D".to_string(), CommandSpec::Composite(composite_cmd(&["d_leaf"])));
        commands.insert("B".to_string(), CommandSpec::Composite(composite_cmd(&["D"])));
        commands.insert("C".to_string(), CommandSpec::Composite(composite_cmd(&["D"])));
        commands.insert("A".to_string(), CommandSpec::Composite(composite_cmd(&["B", "C"])));

        let runner = test_runner(commands);
        let plan = runner
            .expand_to_leaves("A")
            .expect("diamond DAG must expand without a false-positive cycle error");
        assert_eq!(plan, vec!["d_leaf", "d_leaf"]);
    }

    #[test]
    fn expand_to_leaves_deep_cycle() {
        let mut commands = HashMap::new();
        commands.insert("leaf".to_string(), CommandSpec::Exec(echo_cmd("1")));
        commands.insert("level2".to_string(), CommandSpec::Composite(composite_cmd(&["level3"])));
        commands.insert("level3".to_string(), CommandSpec::Composite(composite_cmd(&["level2"])));

        let runner = test_runner(commands);
        assert!(runner.expand_to_leaves("level2").is_err(), "deep cycle should return None");
    }
}

mod cycle_detection_tests {
    use super::*;

    #[test]
    fn expand_to_leaves_cycle_2_nodes() {
        let mut commands = HashMap::new();
        commands.insert("a".to_string(), CommandSpec::Composite(composite_cmd(&["b"])));
        commands.insert("b".to_string(), CommandSpec::Composite(composite_cmd(&["a"])));
        let runner = test_runner(commands);
        assert!(runner.expand_to_leaves("a").is_err(), "2-node cycle should return None");
    }

    #[test]
    fn expand_to_leaves_cycle_3_nodes() {
        let mut commands = HashMap::new();
        commands.insert("a".to_string(), CommandSpec::Composite(composite_cmd(&["b"])));
        commands.insert("b".to_string(), CommandSpec::Composite(composite_cmd(&["c"])));
        commands.insert("c".to_string(), CommandSpec::Composite(composite_cmd(&["a"])));
        let runner = test_runner(commands);
        assert!(
            runner.expand_to_leaves("a").is_err(),
            "3-node cycle a->b->c->a should return None"
        );
    }

    #[test]
    fn expand_to_leaves_self_reference() {
        let mut commands = HashMap::new();
        commands
            .insert("self_ref".to_string(), CommandSpec::Composite(composite_cmd(&["self_ref"])));
        let runner = test_runner(commands);
        assert!(
            runner.expand_to_leaves("self_ref").is_err(),
            "self-referencing command should return None"
        );
    }
}

mod depth_limit_tests {
    use super::*;

    fn create_nested_commands(depth: usize) -> HashMap<String, CommandSpec> {
        let mut commands = HashMap::new();
        for i in 0..depth {
            let name = format!("level_{i}");
            // `i < depth`, so `i + 1 <= depth` and this is exactly `+ 1`.
            let next_name = format!("level_{}", i.saturating_add(1));
            commands.insert(
                name,
                CommandSpec::Composite(ops_core::config::CompositeCommandSpec::new([next_name])),
            );
        }
        commands.insert(format!("level_{depth}"), CommandSpec::Exec(exec_spec("echo", &["leaf"])));
        commands
    }

    #[test]
    fn expand_to_leaves_shallow_nesting_succeeds() {
        let commands = create_nested_commands(10);
        let runner = test_runner(commands);
        let result = runner.expand_to_leaves("level_0");
        assert!(result.is_ok(), "10 levels should be well within limit");
    }

    #[test]
    fn expand_to_leaves_at_depth_limit_succeeds() {
        let commands = create_nested_commands(99);
        let runner = test_runner(commands);
        let result = runner.expand_to_leaves("level_0");
        assert!(
            result.is_ok(),
            "99 levels (depth=99 starting from 0) should succeed at MAX_DEPTH=100"
        );
    }

    #[test]
    fn expand_to_leaves_exceeds_depth_limit_returns_none() {
        let commands = create_nested_commands(101);
        let runner = test_runner(commands);
        let result = runner.expand_to_leaves("level_0");
        assert!(
            matches!(result, Err(ExpandError::DepthExceeded { .. })),
            "101 levels (exceeds MAX_DEPTH=100) should return DepthExceeded"
        );
    }

    /// Counts store walks instead of timing, which was flaky on shared CI: a
    /// single-pass expansion walks exactly once per visited node.
    #[test]
    fn expand_to_leaves_microbench_does_not_regress() {
        let mut commands = HashMap::new();
        for leaf in 0..10 {
            commands
                .insert(format!("leaf_{leaf}"), CommandSpec::Exec(echo_cmd(&format!("{leaf}"))));
        }
        let leaf_names: Vec<String> = (0..10).map(|i| format!("leaf_{i}")).collect();
        let leaf_refs: Vec<&str> = leaf_names.iter().map(String::as_str).collect();
        for mid in 0..50 {
            commands
                .insert(format!("mid_{mid}"), CommandSpec::Composite(composite_cmd(&leaf_refs)));
        }
        let mid_names: Vec<String> = (0..50).map(|i| format!("mid_{i}")).collect();
        let mid_refs: Vec<&str> = mid_names.iter().map(String::as_str).collect();
        commands.insert("root".to_string(), CommandSpec::Composite(composite_cmd(&mid_refs)));

        let runner = test_runner(commands);

        // The counter is process-global, so measure a delta around one call.
        let before = crate::command::resolve::store_walk_count();
        let plan = runner.expand_to_leaves("root").expect("expand");
        let walks = crate::command::resolve::store_walk_count() - before;

        assert_eq!(plan.len(), 50 * 10);

        let nodes = 1 + 50 + (50 * 10);
        assert_eq!(
            walks, nodes,
            "expand_to_leaves must walk the command stores exactly once per \
             visited node ({nodes}); saw {walks}. Twice that means the \
             canonical_id + resolve double-lookup came back (TASK-0766)."
        );
    }

    /// Pins the full chain from `[extend.verify]` at load to the expanded plan.
    #[test]
    #[serial_test::serial]
    fn expand_includes_commands_appended_by_extend_section() {
        let dir = tempfile::tempdir().unwrap();
        // Canonicalized to avoid the symlink-refusal path on symlinked temp dirs.
        let root = dir.path().canonicalize().unwrap_or_else(|_| dir.path().to_path_buf());
        let _xdg = ops_core::test_utils::isolate_global_config(&root);
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
        std::fs::write(
            root.join(".ops.toml"),
            "[commands.extra]\nprogram = \"echo\"\nargs = [\"hi\"]\n\n[extend.verify]\ncommands = [\"extra\"]\n",
        )
        .unwrap();

        let config = ops_core::config::load_config_at(&root).expect("extend config must load");
        let runner = crate::command::CommandRunner::new(config, root);

        let plan = runner.expand_to_leaves("verify").expect("extended verify must expand");
        assert_eq!(
            plan.last().map(ops_core::config::CommandId::as_str),
            Some("extra"),
            "the [extend]-appended command must be the last leaf of the plan"
        );
    }
}

mod after {
    use super::*;

    fn exec_after(names: &[&str]) -> CommandSpec {
        let mut spec = echo_cmd("x");
        spec.after = names.iter().map(ToString::to_string).collect();
        CommandSpec::Exec(spec)
    }

    fn exclusive_exec() -> CommandSpec {
        let mut spec = echo_cmd("x");
        spec.exclusive = true;
        CommandSpec::Exec(spec)
    }

    fn plan_of(steps: Vec<(&str, CommandSpec)>, names: &[&str]) -> CommandRunner {
        let mut commands: HashMap<String, CommandSpec> =
            steps.into_iter().map(|(name, spec)| (name.to_string(), spec)).collect();
        commands.insert("plan".to_string(), CommandSpec::Composite(parallel_cmd(names)));
        test_runner(commands)
    }

    fn leaves(runner: &CommandRunner) -> Vec<String> {
        runner
            .expand_to_leaves("plan")
            .expect("plan expands")
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// Only the dependent moves, so `--raw` and `--dry-run` walk a valid order.
    #[test]
    fn leaves_are_ordered_by_after_and_otherwise_keep_list_order() {
        let runner = plan_of(
            vec![
                ("a", exec_after(&["c"])),
                ("b", CommandSpec::Exec(echo_cmd("b"))),
                ("c", CommandSpec::Exec(echo_cmd("c"))),
                ("d", CommandSpec::Exec(echo_cmd("d"))),
            ],
            &["a", "b", "c", "d"],
        );
        assert_eq!(leaves(&runner), ["b", "c", "a", "d"]);
    }

    #[test]
    fn reordering_never_crosses_an_exclusive_step() {
        let runner = plan_of(
            vec![
                ("fmt", exclusive_exec()),
                ("a", exec_after(&["b"])),
                ("b", CommandSpec::Exec(echo_cmd("b"))),
            ],
            &["fmt", "a", "b"],
        );
        assert_eq!(leaves(&runner), ["fmt", "b", "a"]);
    }

    /// A dependency behind an exclusive step could never finish first.
    #[test]
    fn dependency_in_a_later_stage_is_an_error_naming_both() {
        let runner = plan_of(
            vec![
                ("a", exec_after(&["b"])),
                ("fmt", exclusive_exec()),
                ("b", CommandSpec::Exec(echo_cmd("b"))),
            ],
            &["a", "fmt", "b"],
        );
        let err = runner.expand_to_plan("plan").unwrap_err();
        assert_eq!(
            err,
            ExpandError::AfterLaterStage { step: "a".to_string(), after: "b".to_string() }
        );
    }

    /// An unknown name fails every expansion, as a load error would.
    #[test]
    fn unknown_after_is_an_error_naming_both_commands() {
        let runner = plan_of(
            vec![("a", exec_after(&["biuld"])), ("b", CommandSpec::Exec(echo_cmd("b")))],
            &["b"],
        );
        let err = runner.expand_to_plan("plan").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("`a`") && msg.contains("`biuld`"), "{msg}");
        assert!(matches!(err, ExpandError::UnknownAfter { .. }));
    }

    /// A group is not a step, so the constraint would silently never hold.
    #[test]
    fn after_naming_a_composite_is_an_error() {
        let runner = plan_of(
            vec![
                ("a", exec_after(&["group"])),
                ("group", CommandSpec::Composite(composite_cmd(&["a"]))),
            ],
            &["a"],
        );
        assert!(matches!(runner.expand_to_plan("plan"), Err(ExpandError::AfterComposite { .. })));
    }

    /// A cycle built outside the loader is refused rather than hanging.
    #[test]
    fn cycle_reaching_the_runner_is_an_error() {
        let runner =
            plan_of(vec![("a", exec_after(&["b"])), ("b", exec_after(&["a"]))], &["a", "b"]);
        let err = runner.expand_to_plan("plan").unwrap_err();
        assert_eq!(err, ExpandError::AfterCycle { steps: vec!["a".to_string(), "b".to_string()] });
    }

    #[test]
    fn sequential_group_keeps_list_order() {
        let mut commands = HashMap::new();
        commands.insert("a".to_string(), exec_after(&["b"]));
        commands.insert("b".to_string(), CommandSpec::Exec(echo_cmd("b")));
        commands.insert("seq".to_string(), CommandSpec::Composite(composite_cmd(&["a", "b"])));
        let runner = test_runner(commands);
        let got = runner.expand_to_leaves("seq").expect("expands");
        assert_eq!(got, vec![CommandId::from("a"), CommandId::from("b")]);
    }
}
