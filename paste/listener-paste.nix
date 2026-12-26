{ writeShellApplication, wl-clipboard, dotool, niri, jq }:

writeShellApplication {
  name = "listener-paste";
  runtimeInputs = [ wl-clipboard dotool niri jq ];
  text = builtins.readFile ./listener-paste.bash;
}
