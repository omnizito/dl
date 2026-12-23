#!/bin/sh
# Stand-in for flatpak in the Linux UI test. It keeps its state in the private installation
# that DL passes in FLATPAK_USER_DIR and never uses the network.
set -eu
app=org.vinegarhq.Sober
commit=$(printf '%064d' "$(cat "$DL_STUB/build")")
deploy=${FLATPAK_USER_DIR:-/nonexistent}/app/$app/x86_64/stable
echo "$*" >> "$DL_STUB/calls"
case $1 in
 ps) if [ -e "$DL_STUB/running" ]; then echo "$app"; fi;;
 remotes) if [ -f "$FLATPAK_USER_DIR/repo/config" ]; then echo flathub; fi;;
 remote-add)
  mkdir -p "$FLATPAK_USER_DIR/repo"
  printf '[remote "flathub"]\ngpg-verify=true\ngpg-verify-summary=true\nurl=%s\n' "$5" > "$FLATPAK_USER_DIR/repo/config";;
 remote-info) printf '  Version: 1.7.%s\n   Commit: %s\n' "$(cat "$DL_STUB/build")" "$commit";;
 info)
  [ -f "$deploy/active" ] || { echo "error: $app not installed" >&2; exit 1; }
  printf '  Version: 1.7\n   Origin: flathub\n   Commit: %s\n' "$(cat "$deploy/active")";;
 install)
  echo "Installing app/$app/x86_64/stable"
  sleep "$(cat "$DL_STUB/delay")"
  mkdir -p "$deploy/$commit/files/bin"; echo ok > "$deploy/$commit/files/bin/sober"; echo "$commit" > "$deploy/active";;
 repair)
  echo "[1/1] Verifying flathub:app/$app/x86_64/stable…"
  if grep -q bad "$deploy/$commit/files/bin/sober"; then echo "Object invalid: 00.file"; fi;;
 run)
  echo "$HOME" > "$DL_STUB/running"
  while [ ! -e "$DL_STUB/close" ]; do sleep 0.1; done
  rm -f "$DL_STUB/running" "$DL_STUB/close";;
esac
