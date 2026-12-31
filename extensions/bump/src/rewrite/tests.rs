use super::*;

#[test]
fn a_requirement_keeps_its_operator_and_precision() {
    let minor = Version::new(0, 105, 0);
    for (old, new) in [
        ("0.104", Some("0.105")),
        ("0.104.1", Some("0.105.0")),
        ("=0.104.1", Some("=0.105.0")),
        ("^0.104", Some("^0.105")),
        ("~0.104.1", Some("~0.105.0")),
        (">= 0.104", Some(">= 0.105")),
        ("<=0.104.1", Some("<=0.105.0")),
        ("0.104.*", Some("0.105.*")),
        ("0.104.1-rc.1", Some("0.105.0")),
        ("0", Some("0")),
        ("*", Some("*")),
        ("<0.106", None),
        (">0.104", None),
        (">=0.104, <0.106", None),
        ("nonsense", None),
    ] {
        assert_eq!(move_requirement(old, &minor).as_deref(), new, "{old}");
    }
    let stable = Version::new(1, 0, 0);
    for (old, new) in [("0", "1"), ("0.104", "1.0"), ("0.*", "1.*")] {
        assert_eq!(move_requirement(old, &stable).as_deref(), Some(new), "{old}");
    }
}

fn change(keys: &[&str], old: &str) -> Change {
    let keys = keys.iter().map(|key| (*key).to_owned()).collect();
    Change { keys, old: old.to_owned(), new: "0.2.0".to_owned() }
}

#[test]
fn only_the_named_strings_change() {
    let text = "# 0.1.0\r\n[a]   # kept\r\nv = '0.1.0'\r\nw={ v =\"0.1.0\",x=1 }\r\n";
    let changes = [change(&["a", "w", "v"], "0.1.0"), change(&["a", "v"], "0.1.0")];
    let expected = "# 0.1.0\r\n[a]   # kept\r\nv = '0.2.0'\r\nw={ v =\"0.2.0\",x=1 }\r\n";
    assert_eq!(apply(text, &changes).expect("applied"), expected);
    apply(text, &[change(&["a", "gone"], "0.1.0")]).expect_err("no such key");
    apply(text, &[change(&["a", "v"], "0.1.1")]).expect_err("another value");
    apply(r#"v = "a\"b""#, &[change(&["v"], r#"a"b"#)]).expect_err("an escape");
}

#[test]
fn a_lockfile_must_hold_each_crate_once_at_the_old_version() {
    let entry = |name: &str, rest: &str| {
        format!("[[package]]\nname = {name:?}\nversion = \"0.1.0\"\n{rest}\n")
    };
    let (old, new) = (Version::new(0, 1, 0), Version::new(0, 2, 0));
    let set = |text: &str| apply_to_lockfile(text, &["a"], &old, &new);
    let other = entry("b", "");
    let moved = entry("a", "").replace("0.1.0", "0.2.0") + &other;
    assert_eq!(set(&(entry("a", "") + &other)).expect("set"), moved);
    for (text, reason) in [
        (other, "0 packages named a"),
        (entry("a", "") + &entry("a", ""), "2 packages named a"),
        (entry("a", "source = \"registry+x\"\n"), "not the workspace's crate"),
        (moved, "instead of \"0.1.0\""),
    ] {
        let err = set(&text).expect_err("refused").to_string();
        assert!(err.contains(reason), "{err:?} does not mention {reason:?}");
    }
}
