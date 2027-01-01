ulimit -t 10 2>/dev/null
limit=
command -v timeout >/dev/null && limit="timeout 5"

# The loaded services, and those of the files named here, which may not be loaded.
units() {
  scope=$1; shift
  for file do
    shift
    name=${file##*/}
    case $name in "*.service" | *@.service) ;; *) set -- "$@" "$name" ;; esac
  done
  $limit systemctl "$scope" --no-pager show -p Id,LoadState,ActiveState,SubState,Description,Type,RemainAfterExit,TriggeredBy,CanStart,CanStop,WorkingDirectory,MainPID,MemoryCurrent,CPUUsageNSec,FragmentPath,SourcePath -- "*.service" "$@" 2>&1
}
system_units() {
  [ -z "$systemd" ] || units --system /etc/systemd/system/*.service /run/systemd/generator/*.service
}

# Podman as old as Debian 12 has has no .Label, and .Labels of Docker is one text.
containers() {
  engine=$1 label=$2
  echo "$mark $engine"
  $limit $engine ps -a --no-trunc --format "{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}\t{{.Ports}}\t{{json ($label \"com.docker.compose.project\")}}\t{{json ($label \"com.docker.compose.service\")}}\t{{json ($label \"com.docker.compose.project.working_dir\")}}\t{{json ($label \"PODMAN_SYSTEMD_UNIT\")}}" 2>&1
  echo "$mark $engine-exit $?"
}
all_containers() {
  if command -v docker >/dev/null; then
    # It may be Podman under another name, which is asked below.
    case "$($limit docker --version 2>/dev/null)" in
      *odman*) ;;
      *) containers docker ".Label" ;;
    esac
  fi
  command -v podman >/dev/null && containers podman "index .Labels"
}

# Who LocalDeck is and where the homes of this machine are.
machine_info() {
  echo "$mark system"; uname -s; uname -n
  echo "$mark account"; id -u; id -un; echo "$HOME"
  echo "$mark homes"; cut -d: -f6 /etc/passwd 2>/dev/null | sort -u
}

# Reads what is there by itself. What `system_units` prints is its input.
machine_services() {
  echo "$mark processes"; grep -HE "^(Name|VmRSS):" /proc/[0-9]*/status 2>/dev/null
  echo "$mark cgroups"; grep -H "/." /proc/[0-9]*/cgroup 2>/dev/null
  # From the parent to the start time, without threads of the kernel. The name before it can hold
  # anything, a `)` too.
  if [ -r /proc/uptime ]; then echo "$mark clock"; cat /proc/uptime; getconf CLK_TCK 2>/dev/null; fi
  echo "$mark ticks"; cat /proc/[0-9]*/stat 2>/dev/null | sed -n "/) [A-Z] 2 /d; s/^\([0-9]*\) (.*) [A-Za-z] \(\([-0-9]* \)\{18\}[0-9]*\) .*$/\1 \2/p"
  echo "$mark folders"; ls -l /proc/[0-9]*/cwd 2>/dev/null

  user_units=
  if [ -n "$systemd" ]; then
    echo "$mark systemd"
    user_units=$(units --user "$HOME"/.config/systemd/user/*.service "$XDG_RUNTIME_DIR"/systemd/generator/*.service)
    echo "$mark user-units-exit $?"
    echo "$mark user-units"; printf "%s\n" "$user_units"
  fi
  system_units=$(cat)
  echo "$mark system-units"; printf "%s\n" "$system_units"
}

roots_section() {
  echo "$mark roots"; {
    ls -l /proc/[0-9]*/cwd 2>/dev/null | sed -n "s/^.* -> \//\//p"
    printf "%s\n" "$user_units" "$system_units" | sed -n "s/^WorkingDirectory=!*\//\//p"
  } | sort -u | while IFS= read -r folder; do
    above=$folder
    while [ -n "$above" ] && [ "$above" != / ]; do
      for marker in .git package.json Cargo.toml pyproject.toml go.mod composer.json deno.json compose.yaml compose.yml docker-compose.yml docker-compose.yaml; do
        [ -e "$above/$marker" ] && printf "%s\t%s\t%s\n" "$marker" "$above" "$folder"
      done
      above=${above%/*}
    done
  done
}

# With the control group of each socket, which tells the service of one whose process is hidden.
ports_section() {
  if command -v ss >/dev/null; then echo "$mark ports"; $limit ss -H -tlnpe 2>/dev/null; echo "$mark ports-exit $?"; fi
}

machine() {
  machine_services
  roots_section
  ports_section
}

# What the account may use, and the logs it may read.
capabilities_sections() {
  # The input: folders of projects that were here before, one per line.
  echo "$mark present"; while IFS= read -r folder; do [ -d "$folder" ] && printf "%s\n" "$folder"; done
  if [ -n "$systemd" ]; then
    echo "$mark linger"; $limit loginctl show-user "$(id -u)" -p Linger 2>/dev/null
    if command -v pkcheck >/dev/null; then
      $limit pkcheck --action-id org.freedesktop.systemd1.manage-units --process $$ >/dev/null 2>&1
      echo "$mark polkit $?"
    fi
  fi
  if command -v journalctl >/dev/null; then
    echo "$mark journal"
    for folder in /var/log/journal /run/log/journal; do
      [ -r "$folder/$(cat /etc/machine-id 2>/dev/null)/system.journal" ] && echo system
    done
    $limit journalctl --user -n 1 -q --no-pager >/dev/null 2>&1 && echo user
  fi
}
