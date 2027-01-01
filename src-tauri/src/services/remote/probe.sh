ulimit -t 10 2>/dev/null
limit=
command -v timeout >/dev/null && limit="timeout 5"
echo "$mark system"; uname -s; uname -n
echo "$mark identity"; identity
echo "$mark account"; id -u; id -un; echo "$HOME"
echo "$mark homes"; cut -d: -f6 /etc/passwd 2>/dev/null | sort -u

systemd=
[ -d /run/systemd/system ] && command -v systemctl >/dev/null && systemd=yes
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

# Reads what is there by itself. What `system_units` prints is its input.
machine() {
  echo "$mark processes"; grep -HE "^(Name|VmRSS):" /proc/[0-9]*/status 2>/dev/null
  echo "$mark cgroups"; grep -H "/." /proc/[0-9]*/cgroup 2>/dev/null
  # From the parent to the start time, without threads of the kernel. The name before it can hold
  # anything, a `)` too.
  echo "$mark clock"; cat /proc/uptime; getconf CLK_TCK 2>/dev/null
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

  # With the control group of each socket, which tells the service of one whose process is hidden.
  if command -v ss >/dev/null; then echo "$mark ports"; $limit ss -H -tlnpe 2>/dev/null; echo "$mark ports-exit $?"; fi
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

# Credentials never leave the server: not a token among the arguments, not one in an address, and of
# a credentials file only its name.
no_password="s|//[^/@]*@|//|"
# Of a config only the lines that say where a tunnel leads.
tunnel_config() {
  [ -f "$1" ] && [ -r "$1" ] || return
  echo "file $1"
  lines=$(head -c 65536 "$1" | grep -E "^[[:space:]-]*\"?(tunnel|credentials-file|ingress|hostname|path|service|originRequest)\"?:|^[[:space:]]*-[[:space:]]*$" | sed "$no_password")
  credentials=$(printf "%s\n" "$lines" | sed -n "s/^credentials-file:[[:space:]]*//p" | head -n 1 | tr -d "\"\047\r")
  case $credentials in "~/"*) credentials=$HOME/${credentials#??} ;; esac
  [ -r "$credentials" ] && echo "readable"
  printf "%s\n" "$lines" | sed "s/^/line /"
}
tools() {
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

  if command -v tailscale >/dev/null; then
    # Its JSON may end without a line break.
    echo "$mark tailscale"; $limit tailscale status --json --peers=false 2>&1; exit=$?; echo; echo "$mark tailscale-exit $exit"
    # Only who else than root may change Serve. The rest of these settings stays there.
    prefs=$($limit tailscale debug prefs 2>/dev/null) && { echo "$mark operator"; printf "%s\n" "$prefs" | grep "\"OperatorUser\""; }
    echo "$mark serve"; $limit tailscale serve status --json 2>&1; exit=$?; echo; echo "$mark serve-exit $exit"
  fi

  if command -v cloudflared >/dev/null; then echo "$mark cloudflared"; $limit cloudflared --version 2>&1 | head -n 3; fi
  echo "$mark tunnel-credentials"
  for file in "$HOME"/.cloudflared/*.json /etc/cloudflared/*.json; do [ -r "$file" ] && echo "$file"; done
  echo "$mark tunnel-configs"
  for file in "$HOME"/.cloudflared/config.yml "$HOME"/.cloudflared/config.yaml /etc/cloudflared/config.yml /etc/cloudflared/config.yaml; do
    tunnel_config "$file"
  done
  for process in $(grep -l "^cloudflared" /proc/[0-9]*/comm 2>/dev/null); do
    process=${process%/comm}
    arguments=$(tr "\0" "\n" 2>/dev/null <"$process/cmdline" | sed -e "s/^\(--*\(token\|credentials-contents\)=\).*/\1-/" -e "/^--*\(token\|credentials-contents\)$/{n;s/.*/-/;}" -e "$no_password")
    echo "$mark tunnel-processes"
    echo "pid ${process#/proc/}"
    # Started by a LocalDeck, which names its scripts like this.
    parent=$(sed -n "s/^PPid:[[:space:]]*//p" "$process/status" 2>/dev/null)
    tr "\0" "\n" 2>/dev/null <"/proc/$parent/cmdline" | grep -qx localdeck && echo "own"
    printf "%s\n" "$arguments" | sed "s/^/argument /"
    echo "$mark tunnel-configs"
    tunnel_config "$(printf "%s\n" "$arguments" | sed -n -e "s/^--*config=//p" -e "/^--*config$/{n;p;}" | head -n 1)"
  done
}

# At the same time, because these wait for others most of the time. Each block shows what the one
# before it printed when it is through itself, so nothing is mixed.
tools | {
  all_containers | {
    system_units | machine
    cat
  }
  cat
}
