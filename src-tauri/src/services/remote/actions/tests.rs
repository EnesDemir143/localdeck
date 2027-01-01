use super::files::read;
use super::parts::{checked_unit, ordered, verdict, Kind, Look, Looks, Part, State, Verdict};
use super::start::{plan, Plan};
use super::*;
use crate::models::{ContainerEngine, ContainerInfo, LaunchProfile, RuntimeStatus};
use crate::services::remote::Sections;

fn sections(text: &str) -> Sections {
    Sections::parse(&text.replace("@@", "@@ld-m "), "m")
}

fn part(kind: Kind, name: &str) -> Part {
    Part {
        kind,
        name: name.into(),
        label: name.into(),
        transient: false,
    }
}

fn unit_look(state: &str, result: &str, status: &str, run: &str) -> Look {
    let text = format!(
        "@@user\nResult={result}\nExecMainStatus={status}\nId=w.service\nLoadState=loaded\nActiveState={state}\nInvocationID={run}\n"
    );
    let parts = [part(Kind::UserUnit, "w.service")];
    Looks::parse(&sections(&text), &parts).unwrap().parts[0].clone()
}

#[test]
fn a_name_can_not_be_an_option_a_pattern_or_another_kind_of_unit() {
    for good in ["web.service", "a@b:c_d-1.service", "x\\x2dy.service"] {
        assert_eq!(checked_unit(good).unwrap(), good);
    }
    let long = format!("{}.service", "a".repeat(255));
    for bad in [
        "--now.service",
        "web.timer",
        "web",
        "*.service",
        "a b.service",
        "a/b.service",
        "a;b.service",
        "a\n.service",
        ".service",
        &long,
    ] {
        assert!(checked_unit(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_unit_counts_as_started_only_after_this_start() {
    use ControlAction::{ForceStop, Restart, Start, Stop};
    let before = unit_look("active", "success", "0", "1");
    let judge = |action, now: &Look| verdict(action, true, &before, now);
    let same = unit_look("active", "success", "0", "1");
    assert_eq!(judge(Restart, &same), Verdict::NotYet);
    let restarted = unit_look("active", "success", "0", "2");
    assert_eq!(judge(Restart, &restarted), Verdict::Reached);
    // It has stopped, and the new run hasn't begun.
    let between = unit_look("inactive", "success", "0", "1");
    assert_eq!(judge(Restart, &between), Verdict::NotYet);
    let nameless = unit_look("inactive", "success", "0", "");
    assert_eq!(judge(Restart, &nameless), Verdict::NotYet);
    let old_failure = unit_look("failed", "exit-code", "1", "1");
    assert_eq!(judge(Start, &old_failure), Verdict::NotYet);
    for (result, status, why) in [
        ("exit-code", "3", "ended with status 3"),
        ("signal", "9", "was ended by signal 9"),
        ("oom-kill", "9", "was ended because the memory ran out"),
    ] {
        let failed = unit_look("failed", result, status, "2");
        assert_eq!(judge(Start, &failed), Verdict::Failed(why.into()));
        assert_eq!(judge(Stop, &failed), Verdict::Reached);
        assert_eq!(judge(ForceStop, &failed), Verdict::Reached);
    }
    let job = unit_look("inactive", "success", "0", "2");
    assert_eq!(judge(Start, &job), Verdict::Ended);
    let stopping = unit_look("deactivating", "success", "0", "1");
    assert_eq!(judge(Stop, &stopping), Verdict::NotYet);
}

#[test]
fn a_part_that_is_gone_has_ended_only_if_it_surely_was_started() {
    let parts = [part(Kind::UserUnit, "localdeck-1-1.service")];
    let text = "@@user\nId=localdeck-1-1.service\nLoadState=not-found\nActiveState=inactive\nInvocationID=\n";
    let gone = Looks::parse(&sections(text), &parts).unwrap();
    let gone = &gone.parts[0];
    let judge = |begun| verdict(ControlAction::Start, begun, gone, gone);
    assert_eq!(judge(true), Verdict::Ended);
    assert_eq!(judge(false), Verdict::NotYet, "the connection was lost");
}

#[test]
fn a_command_is_not_running_while_its_shell_reads_the_login_files() {
    let parts = [part(Kind::UserUnit, "localdeck-1-1.service")];
    let text =
        "@@user\nId=localdeck-1-1.service\nLoadState=loaded\nActiveState=active\nInvocationID=1\n";
    let state = |text: &str| Looks::parse(&sections(text), &parts).unwrap().parts[0].state;
    assert_eq!(state(text), State::Up);
    let loading = format!("{text}@@loading localdeck-1-1.service\n");
    assert_eq!(state(&loading), State::Changing);
}

#[test]
fn a_container_is_read_from_its_own_line_and_silence_is_no_answer() {
    let parts = [part(Kind::Podman, "abc123")];
    let look = |line: &str| Looks::parse(&sections(&format!("@@podman\n{line}\n")), &parts);
    let state = |line: &str| look(line).unwrap().parts[0].state;
    for (word, expected) in [
        ("running", State::Up),
        ("exited", State::Down),
        ("created", State::Down),
        ("restarting", State::Changing),
        ("stopping", State::Changing),
    ] {
        let line = format!("abc123 \"{word}\" 0 \"2027\" \"\" \"\" \"\"");
        assert_eq!(state(&line), expected, "{word}");
    }
    assert_eq!(state("Error: no such container abc123"), State::Gone);
    assert_eq!(
        state("Error response from daemon: No such container: abc123"),
        State::Gone
    );
    for unclear in [
        "",
        "Cannot connect to the Docker daemon",
        "Error: no such container other",
        "abc123 \"running\"",
        "abc123 {{{",
        "abc123 1 2 3",
    ] {
        assert!(look(unclear).is_err(), "{unclear}");
    }
}

/// The names in the order they are acted on.
fn order(needs: &[(&str, &str)], action: ControlAction) -> Vec<String> {
    let parts: Vec<Part> = needs.iter().map(|(id, _)| part(Kind::Podman, id)).collect();
    let lines: String = needs
        .iter()
        .map(|(id, needs)| format!("{id} \"exited\" 0 \"1\" \"shop\" \"{id}\" \"{needs}\"\n"))
        .collect();
    let looks = Looks::parse(&sections(&format!("@@podman\n{lines}")), &parts).unwrap();
    let groups = ordered(&parts, &looks.parts, action);
    groups.iter().map(|(_, names)| names.join("+")).collect()
}

#[test]
fn containers_start_after_what_they_need_and_stop_before_it() {
    let shop = [
        ("app", "db:service_healthy:false,cache:service_started"),
        ("cache", ""),
        ("db", ""),
        (
            "proxy",
            "app:service_started:true,elsewhere:service_started:true",
        ),
    ];
    assert_eq!(
        order(&shop, ControlAction::Start),
        ["cache+db", "app", "proxy"]
    );
    assert_eq!(
        order(&shop, ControlAction::Stop),
        ["proxy", "app", "cache+db"]
    );
    let circle = [("a", "b:x"), ("b", "a:x"), ("c", "a:x"), ("d", "")];
    assert_eq!(order(&circle, ControlAction::Start), ["d", "a+b+c"]);
}

fn stopped_project(containers: Vec<ContainerInfo>) -> RemoteProject {
    RemoteProject {
        id: "dir:/srv/web".into(),
        name: "Web".into(),
        detected_name: "Web".into(),
        favorite: false,
        root_path: Some("/srv/web".into()),
        status: RuntimeStatus::Stopped,
        ports: vec![],
        url: None,
        processes: vec![],
        containers,
        units: vec![],
        memory_bytes: 0,
        cpu_percent: None,
        controls: Controls::default(),
        primary_command: None,
        launch_profiles: vec![],
    }
}

#[test]
fn a_start_repeats_the_last_one_then_takes_containers_then_the_command() {
    let container = ContainerInfo {
        id: "docker:abc".into(),
        engine: ContainerEngine::Docker,
        name: "db".into(),
        image: "x".into(),
        state: ContainerState::Finished,
        status: "Exited (0)".into(),
        ports: vec![],
        cpu_percent: None,
        memory_bytes: None,
        controls: Controls {
            start: Availability::yes(),
            ..Controls::default()
        },
    };
    let with_containers = stopped_project(vec![container]);
    let alone = stopped_project(vec![]);
    let command = PrimaryCommand {
        program: "bun".into(),
        args: vec![],
        cwd: "/srv/web".into(),
        label: "bun".into(),
        script: None,
    };
    let last = |profile: Option<&str>, port| LastStart {
        profile_id: profile.map(Into::into),
        port,
    };
    let mut known = RememberedProject {
        id: "dir:/srv/web".into(),
        name: "Web".into(),
        root_path: None,
        display_name: None,
        favorite: false,
        primary_command: Some(command.clone()),
        launch_profiles: vec![LaunchProfile {
            id: "lp-1".into(),
            name: "All".into(),
            commands: vec![command],
        }],
        last_start: Some(last(Some("lp-1"), None)),
        last_seen_at: 0,
    };
    let none = last(None, None);
    let chosen = |project: &RemoteProject, known: &RememberedProject, wanted: &LastStart| {
        plan(project, Some(known), wanted.clone())
    };

    let repeated = chosen(&with_containers, &known, &none).unwrap();
    assert_eq!(repeated, Plan::Commands(last(Some("lp-1"), None)));
    let asked = last(None, Some(3000));
    let plan_of_request = chosen(&with_containers, &known, &asked).unwrap();
    assert_eq!(plan_of_request, Plan::Commands(asked));
    known.launch_profiles.clear();
    let parts = chosen(&with_containers, &known, &none).unwrap();
    assert!(matches!(parts, Plan::Parts(parts) if parts[0].name == "abc"));
    assert_eq!(
        chosen(&alone, &known, &none).unwrap(),
        Plan::Commands(none.clone())
    );
    known.primary_command = None;
    let nothing = chosen(&alone, &known, &none);
    assert!(matches!(nothing, Err(AppError::NoPrimaryCommand)));
}

#[test]
fn files_of_a_server_are_read_by_the_same_rules_and_only_by_known_names() {
    let text = "@@text:package.json\n{\"scripts\":{\"dev\":\"vite\\u001b[31m\"}}\n\n\
        @@text:Makefile\nserve:\n\ttrue\n@@text:makefile\nother:\n\
        @@text:../../escape\nx\n@@file pnpm-lock.yaml\n@@file ../evil\n\
        @@text:Cargo.toml\n[package]\nname = \"x\"\n@@file src/main.rs\n@@folder src-tauri\n";
    let commands = read(&sections(text)).unwrap();
    let ids: Vec<&str> = commands.options.iter().map(|o| &*o.option.id).collect();
    assert_eq!(ids, ["pkg:dev", "make:serve", "cargo:run"]);
    assert_eq!(commands.options[0].option.label, "pnpm run dev");
    assert_eq!(
        commands.options[0].option.detail.as_deref(),
        Some("vite[31m")
    );
    assert!(commands.fingerprint.has("tauri"));
}

#[test]
fn only_ports_that_listen_are_taken() {
    let line = |port: &str, state: &str| {
        format!("   1: 0100007F:{port} 00000000:0000 {state} 00000000:00000000 00:00000000 0 0 1 1")
    };
    assert_eq!(listening_port(&line("0BB8", "0A")), Some(3000));
    assert_eq!(listening_port(&line("0BB8", "01")), None);
    let six = "0: 00000000000000000000000001000000:1F90 0000:0000 0A 0 0A";
    assert_eq!(listening_port(six), Some(8080));
    assert_eq!(listening_port("0A"), None);
}
