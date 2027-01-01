# The sections of `probe_shared.sh` come first. These are what only a remote has.
systemd=
[ -d /run/systemd/system ] && command -v systemctl >/dev/null && systemd=yes

machine_info
echo "$mark identity"; identity

# Credentials never leave the server: not a token among the arguments, not one in an address, and of
# a credentials file only its name.
no_password="s|//[^/@]*@|//|;s|\([?&][A-Za-z0-9_.-]*=\)[^&[:space:]]*|\1-|g"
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
  capabilities_sections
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
    # One argument per line; a line break inside one must not pass for another argument.
    arguments=$(tr "\000\012" "\012\040" 2>/dev/null <"$process/cmdline" | sed -e "s/^\(--*\(token\|credentials-contents\)=\).*/\1-/" -e "/^--*\(token\|credentials-contents\)$/{n;s/.*/-/;}" -e "$no_password")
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
