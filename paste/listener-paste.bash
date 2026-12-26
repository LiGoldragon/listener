# listener-paste: deliver the text on stdin to the focused Wayland window (Niri).
# Every choice comes from the command line; nothing here is a default.
# Exit: 0 delivered, 2 bad arguments, 3 nothing focused, 4 focus query failed,
# 5 the focus moved before the chord, otherwise the exit status of the failing
# tool. On 3, 4 and 5 nothing was sent, and the text is on the clipboard.

usage='usage: listener-paste --chord CHORD --settle MILLISECONDS [--chord-for APP_ID=CHORD]...'

die_usage() {
  printf 'listener-paste: %s\n' "$1" >&2
  exit 2
}

# A chord is modifiers and a key joined by +, such as ctrl+shift+v.
check_chord() {
  case "$1" in
    '' | +* | *+ | *++*) die_usage "not a chord: $1" ;;
  esac
}

chord=
settle=
declare -A chord_for=()

while [ "$#" -gt 0 ]; do
  case "$1" in
    --chord | --chord-for | --settle)
      [ "$#" -ge 2 ] || die_usage "$1 needs a value; $usage"
      case "$1" in
        --chord) check_chord "$2"; chord=$2 ;;
        --settle) settle=$2 ;;
        --chord-for)
          case "$2" in
            ?*=?*) check_chord "${2#*=}"; chord_for["${2%%=*}"]=${2#*=} ;;
            *) die_usage "--chord-for wants APP_ID=CHORD, got: $2" ;;
          esac
          ;;
      esac
      shift 2
      ;;
    *) die_usage "unknown argument: $1; $usage" ;;
  esac
done

[ -n "$chord" ] || die_usage "--chord is required; $usage"
[ -n "$settle" ] || die_usage "--settle is required; $usage"
case "$settle" in
  *[!0-9]*) die_usage "--settle wants whole milliseconds, got: $settle" ;;
esac
# Seconds for sleep, written from the decimal digits themselves: 8 is
# 0.008, 008 is 0.008, 1500 is 1.500. No arithmetic, so no octal reading of
# a leading zero and no overflow.
digits=$settle
while [ "${#digits}" -lt 4 ]; do
  digits=0$digits
done
pause=${digits:0:${#digits}-3}.${digits: -3}

# The clipboard first, byte for byte, so the text survives whatever follows.
# text/plain;charset=utf-8 is the protocol's name for UTF-8 text, not a choice.
wl-copy --type 'text/plain;charset=utf-8'

# The focused window: "none" when nothing is focused, else "<id><TAB><app_id>".
focused() {
  niri msg --json focused-window \
    | jq -r 'if . == null then "none" else "\(.id)\t\(.app_id // "")" end'
}

target=$(focused) || exit 4
[ "$target" != none ] || { echo "no window is focused" >&2; exit 3; }
app_id=${target#*$'\t'}

selected=$chord
if [ -n "$app_id" ] && [ -n "${chord_for[$app_id]+set}" ]; then
  selected=${chord_for[$app_id]}
fi

# The chord was chosen for the target window. After the settle the focus is
# asked again, just before the chord, and a window that changed is sent
# nothing (exit 5). This narrows the race; it does not close it, for the
# chord itself is not bound to a window.
still_target() {
  local now
  now=$(focused) || exit 4
  [ "$now" = "$target" ] || { echo "the focus moved" >&2; exit 5; }
}

# dotool sends key positions through a /dev/uinput device, read with the seat's
# own keymap. It makes its device when it starts; the settle lets the compositor
# take it before the chord, written as dotool's own `key mods+key`.
set +e
{ sleep "$pause" && still_target && printf 'key %s\n' "$selected"; } | dotool
statuses=("${PIPESTATUS[@]}")
set -e
[ "${statuses[0]}" -eq 0 ] || exit "${statuses[0]}"
exit "${statuses[1]}"
