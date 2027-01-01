//! What LocalDeck runs on a server to control something. See `remote/script.rs` for the rules.

/// Reads groups: what kind of thing, the names of some of it, and an empty line. An empty line ends
/// the groups. Prints what each one's manager says about them, and the time there.
pub const LOOK: &str = r#"echo "$mark now $(date +%s)"
while IFS= read -r kind && [ -n "$kind" ]; do
  set --
  while IFS= read -r name && [ -n "$name" ]; do set -- "$@" "$name"; done
  echo "$mark $kind"
  case "$kind" in
  user | system)
    systemctl "--$kind" --no-pager show -p Id,LoadState,ActiveState,SubState,Result,ExecMainStatus,InvocationID -- "$@" </dev/null 2>&1 ;;
  docker | podman)
    "$kind" inspect --type container --format "{{.Id}} {{json .State.Status}} {{json .State.ExitCode}} {{json .State.StartedAt}} {{json (index .Config.Labels \"com.docker.compose.project\")}} {{json (index .Config.Labels \"com.docker.compose.service\")}} {{json (index .Config.Labels \"com.docker.compose.depends_on\")}}" "$@" </dev/null 2>&1 ;;
  esac
  # A command of ours is a shell until that has read its login files.
  [ "$kind" = user ] && for name; do
    case "$name" in localdeck-*)
      pid=$(systemctl --user show -p MainPID --value -- "$name" </dev/null 2>/dev/null)
      { tr "\0" "\n" <"/proc/$pid/cmdline" | grep -qx localdeck-start; } 2>/dev/null && echo "$mark loading $name" ;;
    esac
  done
done"#;

/// Reads what to do and then groups as [`LOOK`] does. Units are not waited for. A start ends with the
/// first group that fails, because the next ones may need it.
pub const ACT: &str = r#"IFS= read -r verb
units() {
  scope=$1; shift
  if [ "$verb" != force ]; then
    systemctl "$scope" --no-ask-password --no-block "$verb" -- "$@"
    return
  fi
  # Killed alone, one that restarts by itself would be back at once.
  systemctl "$scope" --no-ask-password --no-block stop -- "$@" || return
  systemctl "$scope" --no-ask-password kill --signal=SIGKILL -- "$@" 2>/dev/null
  return 0
}
containers() {
  engine=$1; shift
  if [ "$verb" = force ]; then "$engine" kill "$@"; else "$engine" "$verb" "$@"; fi
}
while IFS= read -r kind && [ -n "$kind" ]; do
  set --
  while IFS= read -r name && [ -n "$name" ]; do set -- "$@" "$name"; done
  echo "$mark said"
  case "$kind" in
  user | system) units "--$kind" "$@" </dev/null 2>&1 >/dev/null ;;
  docker | podman) containers "$kind" "$@" </dev/null 2>&1 >/dev/null ;;
  esac
  code=$?
  echo "$mark exit $code"
  [ "$code" = 0 ] || case "$verb" in start | restart) break ;; esac
done"#;

/// Reads the folder, what the names of the project's units look like, the names of the programs and an
/// empty line, and then for each command: its unit, what it is called, how many words it has, and
/// these. An empty line ends the commands.
///
/// bun, nvm and the like are on the `PATH` that the user's login shell sets up. Some only add
/// themselves to the files of an interactive one, which is asked when the first one doesn't know a
/// program. Whatever its files do or print, only the answer counts.
///
/// The manager of the units replaces `$$` by `$`. Each line of a unit's log carries the unit's name as
/// its `SYSLOG_IDENTIFIER`: the journal can't tell the unit of a process that ends right after it
/// has written something.
pub const RUN: &str = r#"IFS= read -r folder
IFS= read -r units
limit=
command -v timeout >/dev/null && limit="timeout 5"
[ -n "$SHELL" ] || SHELL=/bin/sh
case "${SHELL##*/}" in
fish)
  find="command -v \$argv[2]"
  run="exec env \$\$argv[2..-1]" ;;
*)
  find="command -v \"\$1\""
  run="exec \"\$\$@\"" ;;
esac
knows() {
  env -i HOME="$HOME" USER="$(id -un)" LOGNAME="$(id -un)" SHELL="$SHELL" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
    $limit "$SHELL" "$1" "$find" localdeck-find "$2" </dev/null >/dev/null 2>&1
}
set --
while IFS= read -r program && [ -n "$program" ]; do set -- "$@" "$program"; done
if ! [ -d "$folder" ]; then
  echo "$mark no-folder"
else
  for options in -lc -ilc; do
    absent=
    for program; do
      knows "$options" "$program" || { absent=$program; break; }
    done
    [ -z "$absent" ] && break
  done
  if [ -n "$absent" ]; then
    echo "$mark absent"; printf "%s\n" "$absent"
  else
    # The ones that failed are kept until now, so that their end can be read.
    systemctl --user reset-failed -- "$units" </dev/null >/dev/null 2>&1
    while IFS= read -r unit && [ -n "$unit" ]; do
      IFS= read -r label
      IFS= read -r count
      set --
      while [ "$count" -gt 0 ]; do
        IFS= read -r word
        set -- "$@" "$word"
        count=$((count - 1))
      done
      if said=$(systemd-run --user --quiet --unit="$unit" --description="$label" --property=SyslogIdentifier="$unit" --working-directory="$folder" -- "$SHELL" "$options" "$run" localdeck-start "$@" </dev/null 2>&1); then
        echo "$mark started $unit"
      else
        echo "$mark refused"; printf "%s\n" "$said"
        break
      fi
    done
  fi
fi"#;

/// Reads a kind, a name and a time; prints the end of what it has said since then.
pub const LAST_WORDS: &str = r#"IFS= read -r kind
IFS= read -r name
IFS= read -r since
echo "$mark words"
case "$kind" in
user) journalctl --user -q --no-pager -o cat -n 8 --since "@$since" _SYSTEMD_USER_UNIT="$name" + SYSLOG_IDENTIFIER="$name" _UID="$(id -u)" ;;
system) journalctl -q --no-pager -o cat -n 8 --since "@$since" _SYSTEMD_UNIT="$name" ;;
docker | podman) "$kind" logs --tail 8 "$name" 2>&1 ;;
esac </dev/null 2>/dev/null | tail -c 8000"#;

/// Reads a folder, the names of files and an empty line, and then other names. Prints the texts of
/// the first, if they aren't too long, and which of the others are there.
pub const FILES: &str = r#"IFS= read -r folder
if ! cd "$folder" 2>/dev/null; then
  echo "$mark no-folder"
else
  while IFS= read -r name && [ -n "$name" ]; do
    if [ -f "$name" ] && [ -r "$name" ] && [ "$(wc -c <"$name")" -le 262144 ]; then
      echo "$mark text:$name"; cat "$name"; echo
    elif [ -f "$name" ]; then
      echo "$mark file $name"
    fi
  done
  while IFS= read -r name && [ -n "$name" ]; do
    if [ -d "$name" ]; then echo "$mark folder $name"
    elif [ -e "$name" ]; then echo "$mark file $name"; fi
  done
fi"#;

/// What listens, whoever it belongs to. `ss` may be missing, and prints the same.
pub const LISTENING: &str = r#"[ -r /proc/net/tcp ] && echo "$mark listening"
grep -h " 0A " /proc/net/tcp /proc/net/tcp6 2>/dev/null"#;
