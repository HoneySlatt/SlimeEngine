# shellcheck shell=bash
# Starts headless Yunas (ADR-0321, ADR-0337): sourced by scripts/check.sh, scripts/start-times.sh
# and scripts/resources.sh, never run. The script that sources it sets `runtime`, a directory of its
# own that holds the sockets and the logs, and the array `started`, to which each Yuna's pid is added,
# and kills them as it ends.

# Starts a headless Yuna on one output of the mode that the second argument gives, as
# `yuna --help` writes it (WIDTHxHEIGHT@RATE,SCALE), with the options that follow, waits until it
# accepts clients, and sets the variable that the first argument names to its socket, which Yuna
# chooses and prints; `yuna msg` finds its command socket beside it. Its log goes to
# `$runtime/<name>.log`.
start_yuna() {
    local name=$1 mode=$2 socket="" pid
    shift 2
    # Made before Yuna starts, so that the wait below never reads a file not made yet.
    : >"$runtime/$name.env"
    XDG_RUNTIME_DIR=$runtime yuna --headless --agent-seat --output "$mode" "$@" \
        >"$runtime/$name.env" 2>"$runtime/$name.log" &
    pid=$!
    started+=("$pid")
    for _ in $(seq 100); do
        socket=$(sed -n 's/^WAYLAND_DISPLAY=//p' "$runtime/$name.env")
        [ -n "$socket" ] && [ -S "$runtime/$socket" ] && break
        socket=""
        kill -0 "$pid" 2>/dev/null || break
        sleep 0.1
    done
    [ -n "$socket" ] || {
        echo "Yuna did not start:"
        cat "$runtime/$name.log"
        exit 1
    }
    printf -v "$name" '%s' "$socket"
}
