#!/usr/bin/env bash
# Build Linux preview packages without adding third-party package sources.
# Set NIMBRA_BINARY to package a previously built executable and its helper.
set -euo pipefail
cd "$(dirname "$0")/.."

APP_ID=io.github.avdebeer.lookout
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCH="$(uname -m)"
DIST=dist

# Build-time settings for official builds (the usage-count key), kept outside the repo.
# Without the file the build sends no usage counts.
BUILD_ENV="${HOME}/.config/lookout-mail/build.env"
if [ -f "$BUILD_ENV" ]; then
  set -a
  # shellcheck disable=SC1090
  . "$BUILD_ENV"
  set +a
fi

# The sign-in clients, read from oauth.env line by line and never run as a script, unless
# the environment already has them (as in CI).
OAUTH_ENV="${HOME}/.config/lookout-mail/oauth.env"
if [ "${NIMBRA_RELEASE:-}" = "1" ] && [ -z "${NIMBRA_BUILTIN_GOOGLE_CLIENT_ID:-}" ] && [ -f "$OAUTH_ENV" ]; then
  oauth_value() {
    sed -n "s/^[[:space:]]*$1[[:space:]]*=[[:space:]]*//p" "$OAUTH_ENV" | head -1 | tr -d '"'
  }
  export NIMBRA_BUILTIN_GOOGLE_CLIENT_ID="$(oauth_value NIMBRA_GOOGLE_CLIENT_ID)"
  export NIMBRA_BUILTIN_GOOGLE_CLIENT_SECRET="$(oauth_value NIMBRA_GOOGLE_CLIENT_SECRET)"
  export NIMBRA_BUILTIN_MICROSOFT_CLIENT_ID="$(oauth_value NIMBRA_MICROSOFT_CLIENT_ID)"
fi
if [ "${NIMBRA_RELEASE:-}" = "1" ]; then
  for name in NIMBRA_BUILTIN_GOOGLE_CLIENT_ID NIMBRA_BUILTIN_GOOGLE_CLIENT_SECRET NIMBRA_BUILTIN_MICROSOFT_CLIENT_ID; do
    [ -n "${!name:-}" ] || { echo "error: $name is empty: set it or check $OAUTH_ENV" >&2; exit 1; }
  done
  echo "Including the Google and Microsoft sign-in clients"
  # Release builds look for new versions in the website's manifest; the system installs
  # them from the APT or DNF repository (src/update_linux.rs). Others never.
  unset NIMBRA_UPDATE_FEED
fi

# WPE WebKit, from NIMBRA_WPE_DIR (a folder scripts/wpe-build.sh made) or else the one
# linux/wpe.lock pins (scripts/wpe-fetch.sh): the build's libnimbra_wpe.so links it, and the
# packages carry both in <prefix>/lib/lookout-mail.
if [ -n "${NIMBRA_BINARY:-}" ]; then
  BINARY="$NIMBRA_BINARY"
  echo "Packing $BINARY (no build)"
else
  scripts/gpui-patch.sh sync
  if [ -n "${NIMBRA_WPE_DIR:-}" ]; then
    PKG_CONFIG_PATH="$NIMBRA_WPE_DIR/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}" \
      LD_LIBRARY_PATH="$NIMBRA_WPE_DIR/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
      cargo build --release
  else
    cargo build --release
  fi
  BINARY="${CARGO_TARGET_DIR:-target}/release/lookout-mail"
fi
[ -x "$BINARY" ] || { echo "error: no binary at $BINARY" >&2; exit 1; }

# Only a binary built with WPE WebKit takes it along (one built without it shows mail in
# Lookout Mail's own reader). It opens it through the libnimbra_wpe.so built beside it, and only its
# own build's: compared here, as a wrong one would show only once an email is opened
# (src/webview/wpe/loader.rs).
WPE_DIR=""
GLUE="$(dirname "$BINARY")/libnimbra_wpe.so"
wpe_build() { grep -aos 'nimbra-wpe-[0-9a-f]\{16\}' "$1" | sort -u || true; }
build="$(wpe_build "$BINARY")"
[ "$(wpe_build "$GLUE")" = "$build" ] || { echo "error: $BINARY and $GLUE are not from one build" >&2; exit 1; }
if [ -n "$build" ]; then
  WPE_DIR="${NIMBRA_WPE_DIR:-$(scripts/wpe-fetch.sh)}"
  [ -f "$WPE_DIR/lib/libWPEWebKit-2.0.so.1" ] || { echo "error: no WPE WebKit in $WPE_DIR" >&2; exit 1; }
  echo "Including WPE WebKit from $WPE_DIR"
fi

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
mkdir -p "$DIST"

# Lays out <root>/<prefix>: bin/lookout-mail and the share/ files, as they install, and WPE WebKit
# in lib/lookout-mail (its library, the libraries it carries, and its helpers in
# lib/lookout-mail/wpe-webkit-2.0, which it finds beside itself), with the libnimbra_wpe.so the
# binary opens there.
lay_out() {
  local root=$1
  install -Dm755 "$BINARY" "$root/bin/lookout-mail"
  # The assistants' helper (`src/bin/lookout-mail-mcp.rs`), built beside the app.
  install -Dm755 "$(dirname "$BINARY")/lookout-mail-mcp" "$root/bin/lookout-mail-mcp"
  if command -v strip >/dev/null; then
    strip --strip-unneeded "$root/bin/lookout-mail" "$root/bin/lookout-mail-mcp"
  fi
  if [ -n "$WPE_DIR" ]; then
    mkdir -p "$root/lib/lookout-mail"
    (cd "$WPE_DIR/lib" && tar --exclude=./pkgconfig -cf - .) | tar -C "$root/lib/lookout-mail" -xf -
    install -m755 "$GLUE" "$root/lib/lookout-mail/libnimbra_wpe.so"
  fi
  install -Dm644 "linux/$APP_ID.desktop" "$root/share/applications/$APP_ID.desktop"
  install -Dm644 "linux/$APP_ID.metainfo.xml" "$root/share/metainfo/$APP_ID.metainfo.xml"
  local icon size
  for icon in linux/icons/*/"$APP_ID.png"; do
    size="$(basename "$(dirname "$icon")")"
    install -Dm644 "$icon" "$root/share/icons/hicolor/$size/apps/$APP_ID.png"
  done
}

# The tarball.
name="lookout-mail-$VERSION-linux-$ARCH"
tree="$scratch/$name"
lay_out "$tree"
install -m644 LICENSE "$tree/LICENSE"
install -m644 APP_STORE_EXCEPTION.md "$tree/APP_STORE_EXCEPTION.md"

cat >"$tree/install.sh" <<'EOF'
#!/usr/bin/env bash
# Installs Lookout Mail for this user only, into ~/.local (or PREFIX), with no root. It updates
# itself there.
# WPE WebKit comes inside (lib/lookout-mail). Its sandbox needs bubblewrap and xdg-dbus-proxy,
# which most desktops have; on Ubuntu or Debian:
#   sudo apt install bubblewrap xdg-dbus-proxy libsoup-3.0-0 glib-networking hunspell-en-us \
#     libxkbcommon-x11-0 libvulkan1 libegl1 libgles2 libgl1-mesa-dri
# Spell checking uses the system's Hunspell dictionaries (/usr/share/hunspell): one per
# language, such as hunspell-en-us.
set -euo pipefail
cd "$(dirname "$0")"
PREFIX="${PREFIX:-$HOME/.local}"
APP_ID=io.github.avdebeer.lookout

install -Dm755 bin/lookout-mail "$PREFIX/bin/lookout-mail"
install -Dm755 bin/lookout-mail-mcp "$PREFIX/bin/lookout-mail-mcp"
# WPE WebKit, replaced as a whole, where the binary looks for it (../lib/lookout-mail).
if [ -d lib/lookout-mail ]; then
  rm -rf "$PREFIX/lib/lookout-mail"
  mkdir -p "$PREFIX/lib"
  cp -a lib/lookout-mail "$PREFIX/lib/lookout-mail"
fi
# The launcher runs the binary by its full path: ~/.local/bin is not always on the PATH
# the desktop starts apps with.
mkdir -p "$PREFIX/share/applications"
sed "s|^Exec=lookout-mail |Exec=$PREFIX/bin/lookout-mail |" "share/applications/$APP_ID.desktop" \
  >"$PREFIX/share/applications/$APP_ID.desktop"
chmod 644 "$PREFIX/share/applications/$APP_ID.desktop"
install -Dm644 "share/metainfo/$APP_ID.metainfo.xml" "$PREFIX/share/metainfo/$APP_ID.metainfo.xml"
for icon in share/icons/hicolor/*/apps/"$APP_ID.png"; do
  install -Dm644 "$icon" "$PREFIX/$icon"
done

if command -v update-desktop-database >/dev/null; then
  update-desktop-database -q "$PREFIX/share/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null; then
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" || true
fi
echo "Lookout Mail is installed in $PREFIX. Uninstall with ./uninstall.sh"
EOF

cat >"$tree/uninstall.sh" <<'EOF'
#!/usr/bin/env bash
# Takes away what install.sh put in ~/.local (or PREFIX). Mail and settings stay, in
# ~/.local/share/lookout-mail.
set -euo pipefail
PREFIX="${PREFIX:-$HOME/.local}"
APP_ID=io.github.avdebeer.lookout

rm -rf "$PREFIX/lib/lookout-mail"
rm -f "$PREFIX/bin/lookout-mail" "$PREFIX/bin/lookout-mail-mcp" \
  "$PREFIX/share/applications/$APP_ID.desktop" \
  "$PREFIX/share/metainfo/$APP_ID.metainfo.xml" \
  "$PREFIX"/share/icons/hicolor/*/apps/"$APP_ID.png"

if command -v update-desktop-database >/dev/null; then
  update-desktop-database -q "$PREFIX/share/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null && [ -d "$PREFIX/share/icons/hicolor" ]; then
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" || true
fi
echo "Lookout Mail is uninstalled from $PREFIX"
EOF
chmod 755 "$tree/install.sh" "$tree/uninstall.sh"

tarball="$DIST/$name.tar.gz"
tar -C "$scratch" --owner=0 --group=0 --numeric-owner -czf "$tarball" "$name"
echo "$tarball"

# The .deb.
pack_deb() {
debarch="$(dpkg --print-architecture)"
root="$scratch/deb"
lay_out "$root/usr"
install -Dm644 LICENSE "$root/usr/share/doc/lookout-mail/copyright"
install -Dm644 APP_STORE_EXCEPTION.md "$root/usr/share/doc/lookout-mail/APP_STORE_EXCEPTION.md"
mkdir -p "$root/DEBIAN" "$root/etc"
# dpkg's triggers refresh the desktop database and the icon cache. The t64 names are Ubuntu
# 24.04's; each also provides the older name.
local depends="libc6 (>= 2.39), libxkbcommon0, libxkbcommon-x11-0, libxcb1, libvulkan1, libssl3t64 | libssl3, libfontconfig1, libfreetype6"
local recommends="mesa-vulkan-drivers, packagekit"
if [ -n "$WPE_DIR" ]; then
  # What WPE WebKit takes from the system, read from its files by dpkg-shlibdeps (the
  # libraries in lib/lookout-mail are its own), and what its sandbox runs and its network process
  # loads: bubblewrap, xdg-dbus-proxy and GIO's TLS module. dpkg-shlibdeps needs those system
  # libraries installed here (the build job's packages).
  local shlibs="$scratch/shlibdeps" wpe_files wpe_depends
  mkdir -p "$shlibs/debian"
  printf 'Source: lookout-mail\n\nPackage: lookout-mail\nArchitecture: any\n' >"$shlibs/debian/control"
  mapfile -t wpe_files < <(cd "$root/usr/lib/lookout-mail" && ls -1d "$PWD"/libnimbra_wpe.so "$PWD"/*.so.* "$PWD"/wpe-webkit-2.0/WPE*Process "$PWD"/wpe-webkit-2.0/injected-bundle/*.so "$PWD"/enchant-2/*.so)
  wpe_depends="$(cd "$shlibs" && dpkg-shlibdeps -O --ignore-missing-info -l"$root/usr/lib/lookout-mail" \
    "${wpe_files[@]}" 2>"$shlibs/log" | sed -n 's/^shlibs:Depends=//p')" ||
    { sed '/warning:/d' "$shlibs/log" >&2; echo "error: dpkg-shlibdeps failed on WPE WebKit" >&2; exit 1; }
  depends+=", $wpe_depends"
  depends+=", bubblewrap, xdg-dbus-proxy, glib-networking"
  # Its web process draws with EGL and OpenGL ES, which libepoxy opens at run time (so
  # dpkg-shlibdeps can't see them), through Mesa's drivers: without them it aborts
  # ("Could not create surfaceless EGL display").
  depends+=", libegl1, libgles2, libgl1-mesa-dri"
  # Spell checking (the Enchant inside) reads the system's Hunspell dictionaries, and
  # silently does nothing without one. Every Hunspell dictionary provides
  # hunspell-dictionary; English when none is there yet.
  recommends+=", hunspell-en-us | hunspell-dictionary"
  # Ubuntu (24.04 and newer) lets only programs with an AppArmor profile that allows it make
  # the user namespaces bubblewrap needs: an unconfined one that only names Lookout Mail, as
  # Ubuntu's own for Epiphany (also WebKit in bubblewrap). Loaded by postinst, unloaded by
  # postrm; a conffile, so a local change stays.
  install -Dm644 /dev/stdin "$root/etc/apparmor.d/lookout-mail" <<'EOF'
# Lookout Mail's web pages run in WebKit's bubblewrap sandbox, which needs user namespaces. This
# profile allows everything and only names Lookout Mail, as Ubuntu's own profile for Epiphany.
abi <abi/4.0>,
include <tunables/global>

profile lookout-mail /usr/bin/lookout-mail flags=(unconfined) {
  userns,

  # Site-specific additions and overrides. See local/README for details.
  include if exists <local/lookout-mail>
}
EOF
  echo /etc/apparmor.d/lookout-mail >>"$root/DEBIAN/conffiles"
  cat >"$root/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
# Lookout Mail's AppArmor profile (/etc/apparmor.d/lookout-mail), where AppArmor is on.
if [ "$1" = configure ] && command -v apparmor_parser >/dev/null 2>&1 &&
  [ -d /sys/kernel/security/apparmor ]; then
  apparmor_parser -r -T -W /etc/apparmor.d/lookout-mail || true
fi
EOF
  cat >"$root/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = remove ] || [ "$1" = purge ]; then
  if command -v apparmor_parser >/dev/null 2>&1 && [ -d /sys/kernel/security/apparmor ]; then
    apparmor_parser -R /etc/apparmor.d/lookout-mail 2>/dev/null || true
  fi
fi
EOF
  chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/postrm"
fi
cat >"$root/DEBIAN/control" <<EOF
Package: lookout-mail
Version: $VERSION
Architecture: $debarch
Maintainer: Lookout Mail <avdebeer@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" "$root/etc" | awk '{s+=$1} END {print s}')
Depends: $depends
Recommends: $recommends
Section: mail
Priority: optional
Homepage: https://github.com/avdebeer/lookout
Description: A calm, fast email client
 A native email client written in Rust and drawn on the GPU. Every action is
 one key, your mail stays on your computer, and there is nothing in it you did
 not ask for. Gmail, Microsoft and any IMAP account, split inbox, snooze and
 reminders.
EOF
deb="$DIST/lookout-mail_${VERSION}_${debarch}.deb"
dpkg-deb --build --root-owner-group -Zxz "$root" "$deb" >/dev/null
echo "$deb"
}

pack_rpm() {
local top="$scratch/rpmbuild" tree="$scratch/rpm"
lay_out "$tree/usr"
install -Dm644 LICENSE "$tree/usr/share/licenses/lookout-mail/LICENSE"
install -Dm644 APP_STORE_EXCEPTION.md "$tree/usr/share/licenses/lookout-mail/APP_STORE_EXCEPTION.md"
# WPE WebKit in /usr/lib/lookout-mail: its files' system libraries become requirements as the
# binary's do, but the libraries it carries are neither offered to other packages nor asked
# of the system. Its sandbox runs bubblewrap and xdg-dbus-proxy, and its network process
# loads GIO's TLS module (glib-networking), and its web process opens EGL, OpenGL ES and
# Mesa's drivers at run time: named, as nothing links them. Spell checking
# reads the system's Hunspell dictionaries: English recommended (Fedora's name, then
# openSUSE's) when no other is installed.
local wpe_spec="" rpm_wpe_files=""
if [ -n "$WPE_DIR" ]; then
  local carried
  carried="$(cd "$tree/usr/lib/lookout-mail" && ls -1 ./*.so.* | sed 's|^\./||; s|\.so\..*||; s|[.+]|\\\\&|g' | sort -u | paste -sd'|')"
  wpe_spec="%global __provides_exclude_from ^/usr/lib/lookout-mail/.*\$
%global __requires_exclude ^($carried)\\\\.so.*\$
Requires: bubblewrap
Requires: xdg-dbus-proxy
Requires: glib-networking
Requires: libEGL.so.1()(64bit)
Requires: libGLESv2.so.2()(64bit)
Requires: (mesa-dri-drivers or Mesa-dri)
Recommends: (hunspell-en-US or myspell-en_US)"
  rpm_wpe_files="/usr/lib/lookout-mail"
fi
mkdir -p "$top"
cat >"$top/lookout-mail.spec" <<EOF
Name: lookout-mail
Version: $VERSION
Release: 1
Summary: A calm, fast email client
License: GPL-3.0-or-later
URL: https://github.com/avdebeer/lookout
Requires: libvulkan.so.1()(64bit)
Requires: libfontconfig.so.1()(64bit)
$wpe_spec
# Packed from a binary already built and stripped: no debug package, no build-id links,
# and none of the distribution's post-install steps.
%global debug_package %{nil}
%global _build_id_links none
%global __spec_install_post %{nil}

%description
A native email client written in Rust and drawn on the GPU. Every action is one key, your
mail stays on your computer, and there is nothing in it you did not ask for. Gmail,
Microsoft and any IMAP account, split inbox, snooze and reminders.

%install
cp -a "$tree/." "%{buildroot}/"

# openSUSE: the same source for zypper, unless one is there already (left as the person
# left it). Taken away with the package.
%files
%license /usr/share/licenses/lookout-mail/LICENSE
%license /usr/share/licenses/lookout-mail/APP_STORE_EXCEPTION.md
/usr/bin/lookout-mail
/usr/bin/lookout-mail-mcp
$rpm_wpe_files
/usr/share/applications/$APP_ID.desktop
/usr/share/metainfo/$APP_ID.metainfo.xml
/usr/share/icons/hicolor/*/apps/$APP_ID.png
EOF
rpmbuild -bb --quiet --target "$ARCH" --define "_topdir $top" "$top/lookout-mail.spec" >/dev/null
local rpm="$DIST/lookout-mail-$VERSION-1.$ARCH.rpm"
mv "$top/RPMS/$ARCH/lookout-mail-$VERSION-1.$ARCH.rpm" "$rpm"
echo "$rpm"
}

if command -v dpkg-deb >/dev/null; then
  pack_deb
else
  echo "dpkg-deb not found: no .deb" >&2
fi
if command -v rpmbuild >/dev/null; then
  pack_rpm
else
  echo "rpmbuild not found: no .rpm" >&2
fi
