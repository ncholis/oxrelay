use oxrelay::{Home, Operation, Plan, rollback};
use std::fs;

#[test]
fn single_target_update_leaves_other_profile_and_provider_untouched() {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home(tmp.path().canonicalize().unwrap());
    home.register("work").unwrap();
    home.register("personal").unwrap();
    let src = home.0.join("fixture");
    fs::create_dir(&src).unwrap();
    fs::write(
        src.join("SKILL.md"),
        "---\nname: sample\ndescription: fixture\n---",
    )
    .unwrap();
    for name in ["personal", "work"] {
        Plan::new(&home, name.into(), &[0, 1], Operation::Add(src.clone()))
            .unwrap()
            .apply()
            .unwrap();
    }
    fs::write(src.join("extra"), "personal only").unwrap();
    let id = Plan::new(&home, "personal".into(), &[1], Operation::Update(src))
        .unwrap()
        .apply()
        .unwrap();
    for (agent, expected) in [
        (".claude", false),
        (".codex", false),
        (".claude-personal", false),
        (".codex-personal", true),
    ] {
        assert_eq!(
            home.0.join(agent).join("skills/sample/extra").exists(),
            expected
        );
    }
    rollback(&home, &id, false, true).unwrap();
    assert!(!home.0.join(".codex-personal/skills/sample/extra").exists());
}

#[test]
fn second_destination_conflict_keeps_first_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home(tmp.path().canonicalize().unwrap());
    home.register("personal").unwrap();
    let src = home.0.join("fixture");
    fs::create_dir(&src).unwrap();
    fs::write(
        src.join("SKILL.md"),
        "---\nname: sample\ndescription: fixture\n---",
    )
    .unwrap();
    let dest = home.0.join(".codex-personal/skills/sample");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("existing"), "private").unwrap();
    assert!(Plan::new(&home, "personal".into(), &[0, 1], Operation::Add(src)).is_err());
    assert!(!home.0.join(".claude-personal").exists());
    assert_eq!(
        fs::read_to_string(dest.join("existing")).unwrap(),
        "private"
    );
}
