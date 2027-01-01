# The units, containers and capabilities of this machine, in the sections of the batched probe.
# `systemd` is set when a working systemd is there; a stand-in in tests answers `is-system-running`.
systemd=
if command -v systemctl >/dev/null; then
  case "$($limit systemctl is-system-running 2>/dev/null)" in
    running | degraded | starting | stopping | maintenance) systemd=yes ;;
  esac
fi

machine_info

tools() {
  capabilities_sections
}

tools | {
  all_containers | {
    system_units | {
      machine_services
      ports_section
    }
    cat
  }
  cat
}
