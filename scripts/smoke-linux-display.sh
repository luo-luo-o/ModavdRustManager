#!/usr/bin/env bash
# Exercise the native release binary in a private display. No emulator or sample
# instances are needed to verify the real disconnected UI can present a window.
set -euo pipefail
if [[ $# != 2 || ( $2 != x11 && $2 != wayland ) ]]; then
  echo "usage: $0 /path/to/modavd-rust-manager x11|wayland" >&2
  exit 2
fi
bin=$(realpath -- "$1")
backend=$2
[[ -x $bin ]] || { echo "Not executable: $bin" >&2; exit 1; }
temp=$(mktemp -d)
app='' server=''
cleanup() {
  if [[ -n $app ]]; then kill "$app" 2>/dev/null || true; wait "$app" 2>/dev/null || true; fi
  if [[ -n $server ]]; then kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true; fi
  rm -rf -- "$temp"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
export XDG_RUNTIME_DIR="$temp/runtime" HOME="$temp/home"
mkdir -m 700 "$XDG_RUNTIME_DIR" "$HOME"
unset MODAVD_ROOT WAYLAND_DISPLAY WAYLAND_SOCKET DISPLAY XAUTHORITY
export LIBGL_ALWAYS_SOFTWARE=1
# Keep all config, cache and the current directory away from existing installs.
cd "$HOME"
case $backend in
  x11)
    # -displayfd lets Xvfb pick a free display atomically, including parallel CI.
    Xvfb -displayfd 3 -nolisten tcp -screen 0 1280x800x24 \
      3>"$temp/display" >"$temp/server.log" 2>&1 &
    server=$!
    for ((i=0;i<200;i++)); do
      if [[ -s $temp/display ]]; then break; fi
      kill -0 "$server" 2>/dev/null || { cat "$temp/server.log" >&2; exit 1; }
      sleep .1
    done
    display=$(cat "$temp/display")
    [[ $display =~ ^[0-9]+$ ]] || { cat "$temp/server.log" >&2; exit 1; }
    export DISPLAY=":$display" XDG_SESSION_TYPE=x11
    "$bin" --lang en >"$temp/app.log" 2>&1 &
    app=$!
    ;;
  wayland)
    export XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=manager-smoke
    # Weston 12+ accepts --renderer; older headless backends use --use-pixman.
    help=$(weston --help 2>&1)
    renderer=--use-pixman
    if [[ $help == *--renderer* ]]; then renderer=--renderer=pixman; fi
    weston --no-config --backend=headless-backend.so "$renderer" \
      --socket="$WAYLAND_DISPLAY" --idle-time=0 --width=1280 --height=800 \
      >"$temp/server.log" 2>&1 &
    server=$!
    for ((i=0;i<200;i++)); do
      if [[ -S $XDG_RUNTIME_DIR/$WAYLAND_DISPLAY ]]; then break; fi
      kill -0 "$server" 2>/dev/null || { cat "$temp/server.log" >&2; exit 1; }
      sleep .1
    done
    [[ -S $XDG_RUNTIME_DIR/$WAYLAND_DISPLAY ]] || { cat "$temp/server.log" >&2; exit 1; }
    WAYLAND_DEBUG=client "$bin" --lang en >"$temp/app.log" 2>&1 &
    app=$!
    ;;
esac
for ((i=0;i<300;i++)); do
  if ! kill -0 "$app" 2>/dev/null; then break; fi
  if [[ $backend == x11 ]]; then
    # The private X server has no window manager or unrelated client.
    if LC_ALL=C xwininfo -name 'ModAVD Rust Manager' 2>/dev/null | grep -Fq 'Map State: IsViewable'; then
      echo 'X11: application window mapped'
      exit 0
    fi
  else
    # Do not count connecting, merely setting a title, or XWayland fallback
    # as success: require the named toplevel and submission of a real buffer.
    if grep -Eq 'xdg_toplevel[@#][0-9]+\.set_title\("ModAVD Rust Manager"\)' "$temp/app.log" &&
       grep -Eq 'wl_surface[@#][0-9]+\.attach\(wl_buffer[@#][0-9]+' "$temp/app.log"; then
      echo 'Wayland: native toplevel configured and non-null buffer submitted'
      exit 0
    fi
  fi
  sleep .1
done
echo "No rendered $backend window observed" >&2
tail -n 80 "$temp/server.log" "$temp/app.log" >&2
exit 1
