//! What a whole answer of `probe.sh` becomes, on three kinds of servers.

use super::compose::snapshot;
use super::probe::tests::{recorded, ID, MARK};
use super::probe::{parse, Facts};
use super::script::Sections;
use super::units::unit_prefix;
use super::usage::{Samples, Usage};
use crate::models::{
    Availability, ContainerEngine, LaunchProfile, PrimaryCommand, RemoteProject, RemoteSnapshot,
    RuntimeStatus, ServiceUnit, ToolState, TunnelStatus, UnitState,
};
use crate::persistence::{LastStart, RememberedProject};

/// Recorded from a server with Docker as root and an unprivileged account in the `docker` group;
/// names changed.
const DOCKER: &str = r#"@@ld-1f system
Linux
shop
@@ld-1f account
1000
ops
/home/ops
@@ld-1f homes
/home/ops
/root
@@ld-1f processes
/proc/900/status:Name:	node
/proc/900/status:VmRSS:	   50000 kB
/proc/901/status:Name:	nginx
/proc/901/status:VmRSS:	    4000 kB
/proc/902/status:Name:	nginx
/proc/902/status:VmRSS:	    6000 kB
/proc/903/status:Name:	dockerd
/proc/903/status:VmRSS:	   90000 kB
@@ld-1f cgroups
/proc/900/cgroup:0::/system.slice/api.service
/proc/901/cgroup:0::/system.slice/docker-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.scope
/proc/902/cgroup:0::/system.slice/docker-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.scope
/proc/903/cgroup:0::/system.slice/docker.service
@@ld-1f clock
5000.00 1.00
100
@@ld-1f ticks
901 1 1 1 0 -1 0 0 0 0 0 100 0 0 0 20 0 1 0 7
902 1 1 1 0 -1 0 0 0 0 0 100 0 0 0 20 0 1 0 7
@@ld-1f folders
lrwxrwxrwx 1 root root 0 Dec 24 18:31 /proc/900/cwd
@@ld-1f systemd
@@ld-1f user-units-exit 1
@@ld-1f user-units
Failed to connect to user scope bus via local transport: No such file or directory
@@ld-1f system-units
Type=simple
MainPID=900
MemoryCurrent=[not set]
CPUUsageNSec=18446744073709551615
WorkingDirectory=/srv/api
Id=api.service
Description=Shop API
LoadState=loaded
ActiveState=active
SubState=running
FragmentPath=/etc/systemd/system/api.service

Type=notify
MainPID=903
WorkingDirectory=
Id=docker.service
Description=Docker Application Container Engine
LoadState=loaded
ActiveState=active
SubState=running
FragmentPath=/usr/lib/systemd/system/docker.service
@@ld-1f roots
@@ld-1f ports
LISTEN 0 511 0.0.0.0:80 0.0.0.0:* ino:1 sk:1 cgroup:/system.slice/docker.service <->
LISTEN 0 511 127.0.0.1:4000 0.0.0.0:* ino:2 sk:2 cgroup:/system.slice/api.service <->
@@ld-1f ports-exit 0
@@ld-1f docker
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa	proxy	nginx:1	running	Up 3 hours	0.0.0.0:80->80/tcp	""	""	""	""
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb	blog-db-1	postgres:17	exited	Exited (0) 2 days ago		"blog"	"db"	"/srv/blog"	""
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc	crash	x	restarting	Restarting (1) 5 seconds ago		""	""	""	""
@@ld-1f docker-exit 0
@@ld-1f present
@@ld-1f linger
@@ld-1f polkit 1
@@ld-1f journal
@@ld-1f cloudflared
cloudflared version 2026.12.2 (built 2026-12-17T13:15:26Z)
@@ld-1f tunnel-credentials
/home/ops/.cloudflared/6ff42ae2-765d-4adf-8112-31c55c1551ef.json
/home/ops/.cloudflared/notes.json
@@ld-1f tunnel-configs
file /home/ops/.cloudflared/config.yml
readable
line tunnel: shop
line credentials-file: /home/ops/.cloudflared/6ff42ae2-765d-4adf-8112-31c55c1551ef.json
line ingress:
line   - hostname: shop.example.com
line     service: http://localhost:4000
line   - hostname: localhost
line     service: http://localhost:1
line   - service: http_status:404
@@ld-1f tunnel-processes
pid 950
argument cloudflared
argument tunnel
argument run
argument --token
argument -
@@ld-1f tunnel-configs
@@ld-1f end
"#;

/// From Alpine: OpenRC, BusyBox, an old `ss` and nothing else.
const ALPINE: &str = r#"@@ld-1f system
Linux
tiny
@@ld-1f account
0
root
/root
@@ld-1f homes
/root
@@ld-1f processes
/proc/50/status:Name:	node
/proc/50/status:VmRSS:	   30000 kB
@@ld-1f cgroups
/proc/50/cgroup:0::/
@@ld-1f clock
900.00 800.00
@@ld-1f ticks
50 1 1 1 0 -1 0 0 0 0 0 10 0 0 0 20 0 1 0 600
@@ld-1f folders
lrwxrwxrwx    1 root     root             0 Jan  1 10:00 /proc/50/cwd -> /srv/app
@@ld-1f system-units

@@ld-1f roots
package.json	/srv/app	/srv/app
@@ld-1f ports
LISTEN 0 511 127.0.0.1:3000 0.0.0.0:* users:(("node",pid=50,fd=20))
@@ld-1f ports-exit 0
@@ld-1f present
/srv/app
@@ld-1f end
"#;

fn facts(output: &str) -> Facts {
    parse(&Sections::parse(output, MARK)).unwrap()
}

fn look(output: &str, known: &[RememberedProject]) -> RemoteSnapshot {
    snapshot(1, &facts(output), known, &Usage::default(), 1_000_000_000)
}

fn known(id: &str, name: &str, root: &str) -> RememberedProject {
    RememberedProject {
        id: id.into(),
        name: name.into(),
        root_path: Some(root.into()),
        display_name: None,
        favorite: false,
        primary_command: None,
        launch_profiles: Vec::new(),
        last_start: None,
        last_seen_at: 1,
    }
}

fn project<'a>(snapshot: &'a RemoteSnapshot, id: &str) -> &'a RemoteProject {
    let found = snapshot.projects.iter().find(|project| project.id == id);
    found.unwrap_or_else(|| {
        let ids: Vec<_> = snapshot.projects.iter().map(|p| &p.id).collect();
        panic!("{id}: {ids:?}")
    })
}

fn unit<'a>(snapshot: &'a RemoteSnapshot, id: &str) -> &'a ServiceUnit {
    snapshot.units.iter().find(|unit| unit.id == id).unwrap()
}

fn reason(right: &Availability) -> &str {
    assert!(!right.available);
    right.reason.as_deref().unwrap()
}

/// A unit of LocalDeck or of Podman, put in front of the others.
fn with_unit(id: &str, state: &str, more: &str) -> String {
    let block = format!(
        "@@ld-1f user-units\nId={id}\nLoadState=loaded\nActiveState={state}\nSubState=x\nType=simple\n{more}\n\n"
    );
    recorded().replace("@@ld-1f user-units\n", &block)
}

#[test]
fn a_server_with_systemd_and_rootless_podman() {
    let seen = look(&recorded(), &[]);
    let can = &seen.capabilities;
    for right in [
        &can.user_units,
        &can.journal,
        &can.podman,
        &can.start_commands,
    ] {
        assert_eq!(*right, Availability::yes());
    }
    assert!(reason(&can.system_units).contains("without a password"));
    assert!(reason(&can.docker).contains("isn't installed"));

    // No health checks, nothing of the distribution without a port, nothing that isn't there.
    let units: Vec<&str> = seen.units.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(
        units,
        [
            "system:ssh.service",
            "system:tailscaled.service",
            "user:notes-letter.service",
            "user:notes.service",
            "user:terminals.service"
        ]
    );
    let notes = unit(&seen, "user:notes.service");
    assert_eq!(notes.status, "active (running)");
    assert_eq!(notes.memory_bytes, Some(17_432_576));
    assert_eq!(
        notes.project_id.as_deref(),
        Some("dir:/home/dev/projects/notes")
    );
    assert!(notes.controls.stop.available && !notes.controls.start.available);
    assert!(notes.controls.logs.available && !notes.managed);
    let ssh = unit(&seen, "system:ssh.service");
    assert!(reason(&ssh.controls.stop).contains("without a password"));
    assert_eq!(
        ssh.controls.logs.fix_command.as_deref(),
        Some("sudo usermod -aG systemd-journal dev")
    );

    let project = project(&seen, "dir:/home/dev/projects/notes");
    assert!(project.controls.stop.available && project.controls.restart.available);
    // Starting or restarting the project must not send the weekly letter.
    let own: Vec<&str> = project
        .units
        .iter()
        .map(|unit| unit.name.as_str())
        .collect();
    assert_eq!(own, ["notes.service"]);
    let letter = unit(&seen, "user:notes-letter.service");
    assert_eq!(letter.project_id, notes.project_id);
    assert!(letter.controls.start.available);

    assert_eq!(seen.tailscale.state, ToolState::NotReady);
    assert_eq!(seen.tailscale.version.as_deref(), Some("1.106.6"));
    assert_eq!(
        seen.tailscale.fix_command.as_deref(),
        Some("sudo tailscale set --operator=dev")
    );
    let operator = recorded().replace(
        "@@ld-1f operator\n",
        "@@ld-1f operator\n\t\"OperatorUser\": \"dev\",\n",
    );
    assert_eq!(look(&operator, &[]).tailscale.state, ToolState::Ready);
    let unread = operator.replace("{\"TCP\"", "Access denied\n\"TCP\"");
    assert_eq!(look(&unread, &[]).tailscale.state, ToolState::NotReady);
}

#[test]
fn a_process_started_by_hand_keeps_its_project_read_only() {
    let seen = look(&recorded(), &[]);
    let shop = project(&seen, "dir:/home/dev/my shop");
    for right in [
        &shop.controls.stop,
        &shop.controls.restart,
        &shop.controls.force_stop,
    ] {
        assert_eq!(
            reason(right),
            "node was started by hand. Stop it where it was started."
        );
    }
    assert!(reason(&shop.controls.start).contains("already"));
    assert!(reason(&shop.controls.logs).contains("Only containers"));

    // In a terminal that a service holds: stopping that service would end all other terminals too.
    let inside = recorded().replace(
        "/proc/701/cgroup:0::/user.slice/user-1001.slice/session-4.scope",
        "/proc/701/cgroup:0::/user.slice/user-1001.slice/user@1001.service/app.slice/terminals.service/s-1",
    );
    let seen = look(&inside, &[]);
    let shop = project(&seen, "dir:/home/dev/my shop");
    assert!(reason(&shop.controls.stop).contains("inside terminals.service"));
    assert!(shop.units.is_empty());

    let other_user = inside.replace(
        "user@1001.service/app.slice/term",
        "user@1002.service/app.slice/term",
    );
    let seen = look(&other_user, &[]);
    let shop = project(&seen, "dir:/home/dev/my shop");
    assert!(reason(&shop.controls.stop).contains("another user"));
}

#[test]
fn a_server_with_docker_and_services_of_root() {
    let seen = look(DOCKER, &[]);
    let can = &seen.capabilities;
    assert!(can.docker.available && !can.podman.available);
    assert!(!can.user_units.available && !can.start_commands.available);
    assert_eq!(
        can.start_commands.fix_command.as_deref(),
        Some("sudo loginctl enable-linger ops")
    );
    assert!(!can.journal.available);

    // Its folder and its port are hidden from this account, but not from systemd.
    let api = project(&seen, "dir:/srv/api");
    assert_eq!((&api.ports[..], api.processes.len()), (&[4000][..], 1));
    assert!(reason(&api.controls.stop).contains("system services"));
    assert_eq!(
        api.units[0].memory_bytes,
        Some(50_000 * 1024),
        "of its process"
    );

    let proxy = project(&seen, "container:proxy");
    let container = &proxy.containers[0];
    assert_eq!(container.id, format!("docker:{}", "a".repeat(64)));
    assert_eq!(container.engine, ContainerEngine::Docker);
    assert_eq!(container.memory_bytes, Some(10_000 * 1024));
    assert_eq!(
        (proxy.memory_bytes, &proxy.ports[..]),
        (10_000 * 1024, &[80][..])
    );
    assert!(proxy.controls.stop.available && proxy.controls.logs.available);
    assert!(!seen.units.iter().any(|unit| unit.name == "docker.service"));

    let blog = project(&seen, "compose:blog:/srv/blog");
    assert_eq!(blog.status, RuntimeStatus::Stopped);
    assert!(blog.controls.start.available && blog.controls.logs.available);
    assert_eq!(reason(&blog.controls.stop), "It isn't running.");
    assert_eq!(blog.containers[0].memory_bytes, None);

    // One that starts again and again has to be stoppable.
    let crash = project(&seen, "container:crash");
    assert_eq!(crash.status, RuntimeStatus::Partial);
    assert!(crash.controls.stop.available && !crash.controls.start.available);

    let denied = DOCKER.replace("docker-exit 0", "docker-exit 1").replace(
        "@@ld-1f docker\n",
        "@@ld-1f docker\npermission denied while trying to connect\n",
    );
    let docker = look(&denied, &[]).capabilities.docker;
    assert!(reason(&docker).contains("may not use"));
    assert_eq!(
        docker.fix_command.as_deref(),
        Some("sudo usermod -aG docker ops")
    );
}

#[test]
fn named_tunnels_of_a_server() {
    let seen = look(DOCKER, &[]);
    assert_eq!(seen.cloudflared.state, ToolState::Ready);
    let [shop, token] = &seen.tunnels[..] else {
        panic!("{:?}", seen.tunnels);
    };
    assert_eq!(
        shop.id,
        "remote:1:named:6ff42ae2-765d-4adf-8112-31c55c1551ef"
    );
    assert_eq!(shop.name.as_deref(), Some("shop"));
    assert_eq!((shop.status, shop.can_start), (TunnelStatus::Stopped, true));
    let urls: Vec<&str> = shop.routes.iter().map(|route| route.url.as_str()).collect();
    assert_eq!(urls, ["https://shop.example.com"], "never this computer");
    assert_eq!(token.id, "remote:1:process:950");
    assert!(!token.can_stop && token.remote_id == Some(1));

    // As a service runs it, and as LocalDeck does.
    let config = "argument --config\nargument /home/ops/.cloudflared/config.yml\n";
    let service = DOCKER.replace(
        "argument tunnel\nargument run\nargument --token\nargument -\n",
        &format!("{config}argument tunnel\nargument run\n"),
    );
    let seen = look(&service, &[]);
    assert_eq!(seen.tunnels.len(), 1);
    assert_eq!(seen.tunnels[0].status, TunnelStatus::Active);
    assert!(!seen.tunnels[0].can_start);
    let own = DOCKER.replace(
        "pid 950\nargument cloudflared\nargument tunnel\nargument run\nargument --token\nargument -\n",
        "pid 950\nown\nargument cloudflared\nargument tunnel\nargument --url\nargument http://localhost:4000\n",
    );
    assert_eq!(
        look(&own, &[]).tunnels.len(),
        1,
        "LocalDeck lists it itself"
    );

    let unreadable = DOCKER.replace("\nreadable\n", "\n");
    assert!(!look(&unreadable, &[]).tunnels[0].can_start);
}

#[test]
fn a_server_without_systemd() {
    let mut app = known("dir:/srv/app", "App", "/srv/app");
    app.primary_command = Some(command());
    let seen = look(ALPINE, &[app.clone()]);
    for right in [
        &seen.capabilities.user_units,
        &seen.capabilities.system_units,
        &seen.capabilities.start_commands,
        &seen.capabilities.journal,
    ] {
        assert!(reason(right).contains("systemd"));
        assert_eq!(right.fix_command, None, "nothing can change that");
    }
    assert!(seen.units.is_empty() && seen.notes.is_empty());
    assert_eq!(seen.tailscale.state, ToolState::Missing);
    let project = &seen.projects[0];
    assert_eq!(project.ports, [3000]);
    assert!(reason(&project.controls.stop).starts_with("node was started by hand"));

    let stopped = ALPINE.replace("/proc/50/", "/proc/x/");
    let seen = look(&stopped, &[app]);
    assert_eq!(seen.projects[0].status, RuntimeStatus::Stopped);
    assert!(reason(&seen.projects[0].controls.start).contains("systemd"));
}

fn command() -> PrimaryCommand {
    PrimaryCommand {
        program: "bun".into(),
        args: vec!["run".into(), "dev".into()],
        cwd: "/srv/app".into(),
        label: "bun run dev".into(),
        script: None,
    }
}

#[test]
fn remembered_projects_are_listed_while_their_folder_is_there() {
    let mut favourite = known("dir:/home/dev/zoo", "Zoo", "/home/dev/zoo");
    favourite.favorite = true;
    favourite.display_name = Some("My zoo".into());
    favourite.launch_profiles = vec![LaunchProfile {
        id: "p".into(),
        name: "All".into(),
        commands: vec![command()],
    }];
    let mut started = known("dir:/home/dev/api", "Api", "/home/dev/api");
    started.last_start = Some(LastStart::default());
    let all = [
        favourite,
        started,
        known("dir:/home/dev/gone", "Gone", "/home/dev/gone"),
        known("container:old", "old", ""),
    ];
    let output = recorded().replace(
        "@@ld-1f present\n",
        "@@ld-1f present\n/home/dev/zoo\n/home/dev/api\n",
    );
    let seen = look(&output, &all);
    let order: Vec<&str> = seen.projects.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(order, ["My zoo", "my shop", "Notes", "tf", "Api"]);

    let zoo = &seen.projects[0];
    assert_eq!((zoo.detected_name.as_str(), zoo.favorite), ("Zoo", true));
    assert_eq!(zoo.status, RuntimeStatus::Stopped);
    assert!(zoo.controls.start.available, "with its launch profile");
    assert!(!zoo.controls.logs.available, "never started by LocalDeck");
    let api = project(&seen, "dir:/home/dev/api");
    assert!(reason(&api.controls.start).contains("Choose a command"));
    assert!(api.controls.logs.available, "the journal still has them");

    let logs_out = output.replace("Linger=yes", "Linger=no");
    let seen = look(&logs_out, &all);
    let start = &seen.projects[0].controls.start;
    assert!(reason(start).contains("logs out"));
    assert_eq!(
        start.fix_command.as_deref(),
        Some("sudo loginctl enable-linger dev")
    );
}

#[test]
fn compose_stays_in_a_folder_that_had_a_project() {
    let output = recorded().replace(
        "@@ld-1f present\n",
        "@@ld-1f present\n/home/dev/projects/wt\n",
    );
    let wt = known("dir:/home/dev/projects/wt", "Wt", "/home/dev/projects/wt");
    let folder = "/home/dev/projects/wt/deploy";
    let tf = known(&format!("compose:tf:{folder}"), "tf", folder);
    let output = output.replace("@@ld-1f present\n", &format!("@@ld-1f present\n{folder}\n"));
    let seen = look(&output, &[wt, tf]);
    let wt = project(&seen, "dir:/home/dev/projects/wt");
    assert_eq!(
        (wt.containers.len(), wt.status),
        (1, RuntimeStatus::Running)
    );
    let names: Vec<&str> = seen.projects.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        ["my shop", "Notes", "Wt"],
        "not once more as stopped"
    );
}

#[test]
fn a_unit_of_localdeck_belongs_to_the_project_it_was_started_for() {
    let id = "compose:blog:/home/dev/blog";
    let name = format!("{}1.service", unit_prefix(id));
    let output = with_unit(
        &name,
        "active",
        "MainPID=701\nWorkingDirectory=/home/dev/my shop",
    )
    .replace(
        "/proc/701/cgroup:0::/user.slice/user-1001.slice/session-4.scope",
        &format!(
            "/proc/701/cgroup:0::/user.slice/user-1001.slice/user@1001.service/app.slice/{name}"
        ),
    );
    let seen = look(&output, &[known(id, "blog", "/home/dev/blog")]);
    let blog = project(&seen, id);
    assert!(blog.units[0].managed);
    assert_eq!((blog.processes.len(), &blog.ports[..]), (1, &[3000][..]));
    assert!(blog.controls.stop.available && blog.controls.force_stop.available);
    assert!(!seen
        .projects
        .iter()
        .any(|p| p.id == "dir:/home/dev/my shop"));

    // Without LocalDeck knowing the project, it is a service like any other.
    let seen = look(&output, &[]);
    let shop = project(&seen, "dir:/home/dev/my shop");
    assert!(!shop.units[0].managed && shop.controls.stop.available);

    let failed = with_unit(&name, "failed", "WorkingDirectory=/home/dev/blog");
    let seen = look(&failed, &[known(id, "blog", "/home/dev/blog")]);
    let blog = project(&seen, id);
    assert_eq!(blog.status, RuntimeStatus::Stopped);
    assert_eq!(blog.units[0].state, UnitState::Failed);
}

#[test]
fn a_container_of_a_service_is_controlled_through_it_alone() {
    // Compose writes this name into its containers even if there is no such service.
    let alone = look(&recorded(), &[]);
    let tf = project(&alone, "compose:tf:/home/dev/projects/wt/deploy");
    assert!(tf.containers[0].controls.stop.available && tf.units.is_empty());

    let output = with_unit(
        "podman-compose@tf.service",
        "active",
        "FragmentPath=/run/user/1001/systemd/generator/tf.service\n\
         SourcePath=/home/dev/.config/containers/systemd/tf.container",
    );
    let seen = look(&output, &[]);
    let tf = project(&seen, "compose:tf:/home/dev/projects/wt/deploy");
    assert!(reason(&tf.containers[0].controls.stop).contains("podman-compose@tf.service"));
    assert!(tf.containers[0].controls.logs.available);
    assert!(tf.units[0].controls.stop.available && tf.controls.stop.available);
    assert_eq!(tf.containers[0].id, format!("podman:{ID}"));
}

#[test]
fn two_looks_give_the_cpu_of_processes_containers_and_services() {
    let mut samples = Samples::default();
    let first = facts(&recorded());
    let usage = samples.add(&first);
    let seen = snapshot(1, &first, &[], &usage, 0);
    assert!(seen.projects.iter().all(|p| p.cpu_percent.is_none()));

    let later = recorded()
        .replace("843798.44", "843802.44")
        // Notes: 100 ticks in 4 s. The container: 200 ticks.
        .replace(" 1000 200 0 0", " 1060 240 0 0")
        .replace(" 50 50 0 0", " 150 150 0 0")
        .replace("CPUUsageNSec=84268613000", "CPUUsageNSec=86268613000");
    let later = facts(&later);
    let usage = samples.add(&later);
    let seen = snapshot(1, &later, &[], &usage, 0);
    let notes = project(&seen, "dir:/home/dev/projects/notes");
    assert_eq!(notes.processes[0].cpu_percent, Some(25.0));
    assert_eq!(notes.units[0].cpu_percent, Some(50.0), "as systemd counts");
    let tf = project(&seen, "compose:tf:/home/dev/projects/wt/deploy");
    assert_eq!(tf.containers[0].cpu_percent, Some(50.0));
    assert_eq!(tf.cpu_percent, Some(50.0));
}
