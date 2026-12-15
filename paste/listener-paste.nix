{ writeShellApplication, wl-clipboard, wtype, dotool, niri, jq }:

writeShellApplication {
  name = "listener-paste";
  runtimeInputs = [ wl-clipboard wtype dotool niri jq ];
  text = builtins.readFile ./listener-paste.bash;
}
