# listener-paste: deliver the text on stdin to the focused Wayland window (Niri).
# Every choice comes from the command line; nothing here is a default.
# Exit: 0 delivered, 2 bad arguments, 3 nothing focused, 4 focus query failed,
# otherwise the exit status of the failing tool.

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
fi

# paste: the clipboard first, byte for byte, so the text survives whatever follows.
# text/plain;charset=utf-8 is the protocol's name for UTF-8 text, not a choice.
if [ "$mode" = paste ]; then
  wl-copy --type 'text/plain;charset=utf-8'
fi

# The focused window: "none" when nothing is focused, else "window<TAB>app_id".
focus=$(niri msg --json focused-window | jq -r 'if . == null then "none" else "window\t" + (.app_id // "") end') || exit 4
[ "$focus" != none ] || exit 3
app_id=${focus#window$'\t'}

if [ "$mode" = type ]; then
  exec wtype -
fi

selected=$chord
if [ -n "$app_id" ] && [ -n "${chord_for[$app_id]+set}" ]; then
  selected=${chord_for[$app_id]}
fi

pause="$((settle / 1000)).$(printf '%03d' "$((settle % 1000))")"

# dotool makes its device when it starts; the settle lets the compositor take
# the new device before the chord, written as dotool's own `key mods+key`.
if [ "$injector" = dotool ]; then
  { sleep "$pause"; printf 'key %s\n' "$selected"; } | dotool
  exit "${PIPESTATUS[1]}"
fi

sleep "$pause"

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
