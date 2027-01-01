ulimit -t 10 2>/dev/null
export LC_ALL=C PATH="$PATH:/usr/sbin:/sbin:/usr/local/bin:/snap/bin"
echo "@@ld system"; uname -s; uname -n; id -u
echo "@@ld homes"; cut -d: -f6 /etc/passwd | sort -u
echo "@@ld processes"; grep -HE "^(Name|PPid|Uid|VmRSS):" /proc/[0-9]*/status 2>/dev/null
echo "@@ld cgroups"; grep -H "" /proc/[0-9]*/cgroup 2>/dev/null
echo "@@ld folders"; ls -l /proc/[0-9]*/cwd 2>/dev/null
echo "@@ld roots"; ls -l /proc/[0-9]*/cwd 2>/dev/null | sed -n "s/^.* -> \//\//p" | sort -u | while IFS= read -r d; do
  p=$d
  while [ -n "$p" ] && [ "$p" != / ]; do
    for m in .git package.json Cargo.toml pyproject.toml go.mod composer.json deno.json compose.yaml compose.yml docker-compose.yml docker-compose.yaml; do
      [ -e "$p/$m" ] && printf "%s\t%s\t%s\n" "$m" "$p" "$d"
    done
    p=${p%/*}
  done
done
echo "@@ld ports"; command -v ss >/dev/null && ss -H -tlnp 2>/dev/null; echo "@@ld ports-exit $?"
for t in docker podman; do if command -v $t >/dev/null; then echo "@@ld $t"; $t ps -a --no-trunc --format "{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}\t{{.Ports}}\t{{.Label \"com.docker.compose.project\"}}\t{{.Label \"com.docker.compose.service\"}}\t{{.Label \"com.docker.compose.project.working_dir\"}}" 2>&1; echo "@@ld $t-exit $?"; fi; done
if command -v tailscale >/dev/null; then echo "@@ld serve"; tailscale serve status --json 2>&1; echo "@@ld serve-exit $?"; fi
echo "@@ld end"
