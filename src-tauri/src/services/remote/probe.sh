ulimit -t 10 2>/dev/null
export LC_ALL=C PATH="$PATH:/usr/sbin:/sbin:/usr/local/bin:/snap/bin"
limit=
mark="@@ld-$1"
command -v timeout >/dev/null && limit="timeout 5"
echo "$mark system"; uname -s; uname -n
echo "$mark homes"; cut -d: -f6 /etc/passwd 2>/dev/null | sort -u
echo "$mark processes"; grep -HE "^(Name|VmRSS):" /proc/[0-9]*/status 2>/dev/null
echo "$mark cgroups"; grep -H "" /proc/[0-9]*/cgroup 2>/dev/null
echo "$mark folders"; ls -l /proc/[0-9]*/cwd 2>/dev/null
echo "$mark roots"; ls -l /proc/[0-9]*/cwd 2>/dev/null | sed -n "s/^.* -> \//\//p" | sort -u | while IFS= read -r folder; do
  above=$folder
  while [ -n "$above" ] && [ "$above" != / ]; do
    for marker in .git package.json Cargo.toml pyproject.toml go.mod composer.json deno.json compose.yaml compose.yml docker-compose.yml docker-compose.yaml; do
      [ -e "$above/$marker" ] && printf "%s\t%s\t%s\n" "$marker" "$above" "$folder"
    done
    above=${above%/*}
  done
done
if command -v ss >/dev/null; then echo "$mark ports"; $limit ss -H -tlnp 2>/dev/null; echo "$mark ports-exit $?"; fi
# Podman as old as Debian 12 has has no .Label, and .Labels of Docker is one text.
containers() {
  engine=$1 label=$2
  echo "$mark $engine"
  $limit $engine ps -a --no-trunc --format "{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}\t{{.Ports}}\t{{json ($label \"com.docker.compose.project\")}}\t{{json ($label \"com.docker.compose.service\")}}\t{{json ($label \"com.docker.compose.project.working_dir\")}}" 2>&1
  echo "$mark $engine-exit $?"
}
if command -v docker >/dev/null; then
  # It may be Podman under another name, which is asked below.
  case "$($limit docker --version 2>/dev/null)" in
    *odman*) ;;
    *) containers docker ".Label" ;;
  esac
fi
command -v podman >/dev/null && containers podman "index .Labels"
if command -v tailscale >/dev/null; then echo "$mark serve"; $limit tailscale serve status --json 2>&1; echo "$mark serve-exit $?"; fi
echo "$mark end"
