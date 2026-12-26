# listener-paste: deliver the text on stdin to the focused Wayland window (Niri).
# Every choice comes from the command line; nothing here is a default.
# Exit: 0 delivered, 2 bad arguments, 3 nothing focused, 4 focus query failed,
# 5 the focus moved before the chord, otherwise the exit status of the failing
# tool. On 3, 4 and 5 nothing was sent, and in paste mode the text is on the
# clipboard: Listener then runs its CopyProgram.

usage='usage: listener-paste --mode paste|type --injector wtype|dotool [--chord CHORD --settle MILLISECONDS [--chord-for APP_ID=CHORD]...]'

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

mode=
injector=
chord=
settle=
declare -A chord_for=()

while [ "$#" -gt 0 ]; do
  case "$1" in
    --mode | --injector | --chord | --chord-for | --settle)
      [ "$#" -ge 2 ] || die_usage "$1 needs a value; $usage"
      case "$1" in
        --mode) mode=$2 ;;
        --injector) injector=$2 ;;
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

case "$mode" in
  paste | type) ;;
  '') die_usage "--mode is required; $usage" ;;
  *) die_usage "--mode must be paste or type, got: $mode" ;;
esac

# wtype sends through Wayland's virtual keyboard, with a keymap of its own;
# dotool sends key positions through a /dev/uinput device, read with the
# seat's own keymap (as Wispr Flow's helper does), and cannot type text.
case "$injector" in
  wtype) ;;
  dotool) [ "$mode" = paste ] || die_usage "--mode type needs --injector wtype" ;;
  '') die_usage "--injector is required; $usage" ;;
  *) die_usage "--injector must be wtype or dotool, got: $injector" ;;
esac

if [ "$mode" = paste ]; then
  [ -n "$chord" ] || die_usage "--chord is required with --mode paste; $usage"
  [ -n "$settle" ] || die_usage "--settle is required with --mode paste; $usage"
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
fi

# paste: the clipboard first, byte for byte, so the text survives whatever follows.
# text/plain;charset=utf-8 is the protocol's name for UTF-8 text, not a choice.
if [ "$mode" = paste ]; then
  wl-copy --type 'text/plain;charset=utf-8'
fi

# The focused window: "none" when nothing is focused, else "<id><TAB><app_id>".
# The answer must be one value as jq reads it: null, or a window whose id jq
# spells in decimal digits alone, at most twenty, and whose app_id is a string
# with no control character, or null. Any other answer, empty, several,
# unreadable or mistyped, is a failed query: nothing is sent to a window that
# was not named. The id is judged by jq's spelling of the number it read
# (`tojson`), so a fraction, an exponent or an infinity is refused rather than
# rounded. jq reads a few spellings JSON forbids, a leading plus, a leading zero
# or a bare trailing point, as the plain number, and such an id passes as that
# number: the check is of jq's reading, not of the bytes Niri wrote.
focused() {
  niri msg --json focused-window | jq -rs '
    if length != 1 then error("not one answer") else .[0] end
    | if . == null then "none"
      elif type == "object"
        and (.id | type) == "number" and (.id | tojson | test("^[0-9]{1,20}$"))
        and ((.app_id | type) == "string" and (.app_id | explode | all(. >= 32 and . != 127))
             or .app_id == null)
      then "\(.id | tojson)\t\(.app_id // "")"
      else error("not a window") end'
}

target=$(focused) || exit 4
[ "$target" != none ] || { echo "no window is focused" >&2; exit 3; }
app_id=${target#*$'\t'}

if [ "$mode" = type ]; then
  exec wtype -
fi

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

# dotool makes its device when it starts; the settle lets the compositor take
# the new device before the chord, written as dotool's own `key mods+key`.
if [ "$injector" = dotool ]; then
  set +e
  { sleep "$pause" && still_target && printf 'key %s\n' "$selected"; } | dotool
  statuses=("${PIPESTATUS[@]}")
  set -e
  [ "${statuses[0]}" -eq 0 ] || exit "${statuses[0]}"
  exit "${statuses[1]}"
fi

sleep "$pause"
still_target

IFS=+ read -r -a parts <<<"$selected"
key=${parts[${#parts[@]} - 1]}
args=()
for ((i = 0; i < ${#parts[@]} - 1; i++)); do
  args+=(-M "${parts[i]}")
done
args+=(-k "$key")
for ((i = ${#parts[@]} - 2; i >= 0; i--)); do
  args+=(-m "${parts[i]}")
done
exec wtype "${args[@]}"
