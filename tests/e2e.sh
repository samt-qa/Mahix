#!/bin/bash
# Full cycle under Wine, in a throwaway prefix: uninstall -> preview -> clean -> restore.
# Needs: wine, mingw-w64, and a release build for x86_64-pc-windows-gnu.
set -u
EXE="$(cd "$(dirname "$0")/.." && pwd)/target/x86_64-pc-windows-gnu/release/zalix.exe"
P=$(mktemp -d "$HOME/zalix-e2e.XXXXXX"); C="$P/drive_c"
WINE=$(command -v wine64 || echo /usr/lib/wine/wine64)
w() { env -i HOME="$HOME" PATH="$PATH" WINEPREFIX="$P" WINEDEBUG=-all \
      WINEDLLOVERRIDES="mscoree,mshtml=" timeout 60 "$WINE" "$@" 2>/dev/null | tr -d '\r'; return "${PIPESTATUS[0]}"; }
a() { w "$EXE" "$@"; }
trap 'w wineboot -k; rm -rf "$P"' EXIT
fail=0
ok() { if eval "$2"; then echo "ok    $1"; else echo "FAIL  $1"; fail=1; fi; }
w wineboot -i

PF="$C/Program Files"; PD="$C/ProgramData"
LOCAL=$(ls -d "$C"/users/*/AppData/Local | grep -v Public | head -1)
a snapshot 'C:\before.json' >/dev/null

mkdir -p "$PF/Acme/Foo Player" "$PF/Acme/Bar" "$PD/Foo Player" "$LOCAL/Foo Player/cache" "$C/Stuff" "$PF/Other/Foo Player"
echo data > "$LOCAL/Foo Player/cache/settings.txt"; echo mine > "$C/Stuff/my-file.txt"
cat > "$C/fixture.reg" <<'R'
REGEDIT4

[HKEY_LOCAL_MACHINE\Software\Microsoft\Windows\CurrentVersion\Uninstall\Foo]
"DisplayName"="Foo Player 2.1"
"Publisher"="Acme Inc."
"InstallLocation"="C:\\Stuff"
"UninstallString"="\"C:\\windows\\system32\\reg.exe\" delete HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Foo /f"

[HKEY_LOCAL_MACHINE\Software\Microsoft\Windows\CurrentVersion\Uninstall\Bar]
"DisplayName"="Bar"
"Publisher"="Acme Inc."

[HKEY_CURRENT_USER\Software\Foo Player]
"Name"="x"
"Bin"=hex:01,02,ff
"Num"=dword:0000002a

[HKEY_CURRENT_USER\Software\Foo Player\Sub]
@="default"

[HKEY_LOCAL_MACHINE\Software\Wow6432Node\Acme\Foo Player]
"View"="32"
R
w regedit /S 'C:\fixture.reg'
key() { w reg query "$1" /s; }
K1=$(key 'HKCU\Software\Foo Player'); K2=$(key 'HKLM\Software\Wow6432Node\Acme\Foo Player')
ok "fixture registry exists" '[[ $K1 == *Sub* && $K2 == *View* ]]'

a snapshot 'C:\after.json' >/dev/null
D=$(a diff 'C:\before.json' 'C:\after.json')
ok "snapshot diff finds new folders and keys" '[[ $D == *"+ C:\\ProgramData\\Foo Player"* && $D == *"+ HKCU\\Software\\Foo Player"* ]]'

L=$(a list); ok "list shows the program" '[[ $L == *"Foo Player 2.1"* ]]'
a clean Foo --yes >/dev/null; rc=$?
ok "clean refuses while installed" '[[ $rc -ne 0 && -d "$PD/Foo Player" ]]'
a uninstall "Foo Player 2.1" --wait 5 >/dev/null; rc=$?
ok "uninstall removes the registration" '[[ $rc -eq 0 ]]'

T=$(a leftovers "Foo Player 2.1"); echo "$T" | sed 's/^/      | /'
a clean "Foo Player 2.1" >/dev/null
ok "preview changes nothing" '[[ -d "$PD/Foo Player" && -d "$LOCAL/Foo Player" ]]'

O=$(a clean "Foo Player 2.1" --yes); rc=$?; echo "$O" | sed 's/^/      | /'
ok "clean succeeds" '[[ $rc -eq 0 ]]'
ok "leftover folders are gone" '[[ ! -e "$PF/Acme/Foo Player" && ! -e "$PD/Foo Player" && ! -e "$LOCAL/Foo Player" ]]'
G=$(key 'HKCU\Software\Foo Player')$(key 'HKLM\Software\Wow6432Node\Acme\Foo Player')
ok "leftover keys are gone in both views" '[[ $G != *Sub* && $G != *View* ]]'
ok "neighbour, unrelated and generic folders are untouched" \
   '[[ -d "$PF/Acme/Bar" && -d "$PF/Other/Foo Player" && -f "$C/Stuff/my-file.txt" ]]'

ID=$(echo "$O" | sed -n 's/^Undo with: zalix restore //p')
a restore "$ID" >/dev/null; rc=$?
ok "restore succeeds" '[[ $rc -eq 0 ]]'
ok "files are back with their content" '[[ $(cat "$LOCAL/Foo Player/cache/settings.txt") == data && -d "$PD/Foo Player" ]]'
ok "registry is identical" '[[ $(key "HKCU\\Software\\Foo Player") == "$K1" && $(key "HKLM\\Software\\Wow6432Node\\Acme\\Foo Player") == "$K2" ]]'
exit $fail
