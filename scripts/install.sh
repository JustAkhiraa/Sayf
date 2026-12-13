#!/bin/sh
# Install the latest stable release, or refresh an existing managed installation.
set -eu
umask 077
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) target=macos-arm64 ;;
  Darwin-x86_64) target=macos-x86_64 ;;
  Linux-x86_64) target=linux-x86_64 ;;
  *) echo "Sayf : aucune archive pour cette plateforme." >&2; exit 1 ;;
esac
root="$HOME/.local/share/sayf"
bin="$root/bin"
mkdir -p "$bin"
tmp=$(mktemp -d "$root/.download.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
base=https://github.com/JustAkhiraa/Sayf/releases
fetch() {
  curl -q -fsSL --proto '=https' --proto-redir '=https' --connect-timeout 8 --max-time 120 --retry 2 "$1" -o "$2"
}
fetch "$base/latest/download/SHA256SUMS" "$tmp/sums"
archive=$(awk -v target="$target" '$2 ~ ("^sayf-[0-9]+[.][0-9]+[.][0-9]+-" target "[.]zip$") {print $2; exit}' "$tmp/sums")
[ -n "$archive" ] || { echo "Archive $target indisponible" >&2; exit 1; }
version=$(echo "$archive" | cut -d- -f2)
expected=$(awk -v name="$archive" '$2==name {print $1; exit}' "$tmp/sums")
if [ -n "${SAYF_CURRENT_VERSION:-}" ]; then
  if ! awk -v old="$SAYF_CURRENT_VERSION" -v new="$version" 'BEGIN {
    split(old,a,"[.]"); split(new,b,"[.]");
    for(i=1;i<=3;i++) if(a[i]+0!=b[i]+0) exit !(b[i]+0>a[i]+0);
    exit 1
  }'; then
    echo "Sayf $SAYF_CURRENT_VERSION est à jour."
    exit 0
  fi
fi
fetch "$base/download/v$version/$archive" "$tmp/app.zip"
if command -v sha256sum >/dev/null; then
  actual=$(sha256sum "$tmp/app.zip" | awk '{print $1}')
else
  actual=$(shasum -a 256 "$tmp/app.zip" | awk '{print $1}')
fi
[ -n "$actual" ] && [ "$actual" = "$expected" ] || { echo "Somme SHA-256 incorrecte" >&2; exit 1; }
member="${archive%.zip}/sf"
if command -v unzip >/dev/null; then
  unzip -p "$tmp/app.zip" "$member" > "$tmp/sf"
elif command -v python3 >/dev/null; then
  python3 -c 'import sys,zipfile; sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read(sys.argv[2]))' "$tmp/app.zip" "$member" > "$tmp/sf"
else
  echo "Installez unzip ou Python 3 puis réessayez." >&2
  exit 1
fi
chmod 755 "$tmp/sf"
[ "$("$tmp/sf" --version | awk '{print $NF}')" = "$version" ] || exit 1
ln -s sf "$tmp/sayf"
mv -f "$tmp/sf" "$bin/sf"
mv -f "$tmp/sayf" "$bin/sayf"
printf '%s\n' "$version" > "$tmp/managed"
mv -f "$tmp/managed" "$bin/.sayf-managed"
if [ -z "${SAYF_CURRENT_VERSION:-}" ]; then
  case "${SHELL:-}" in
    */zsh) profiles="${ZDOTDIR:-$HOME}/.zshrc" ;;
    */bash) profiles="$HOME/.bashrc" ;;
    *) profiles="$HOME/.profile" ;;
  esac
  add_path() {
    line='export PATH="$HOME/.local/share/sayf/bin:$PATH"'
    grep -Fqx "$line" "$1" 2>/dev/null || printf '\n%s\n' "$line" >> "$1"
  }
  add_path "$profiles"
  if [ "$profiles" = "$HOME/.bashrc" ]; then
    for file in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; do
      if [ -f "$file" ]; then add_path "$file"; break; fi
    done
  fi
fi
echo "✓ Sayf $version installé · lancez sf"
