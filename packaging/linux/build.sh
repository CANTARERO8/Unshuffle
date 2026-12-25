#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
test -n "$version"
test "$(dpkg --print-architecture)" = amd64
mkdir -p target/installers
stage=$(mktemp -d target/deb.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT

install -Dm755 target/release/unshuffle-rows "$stage/usr/bin/unshuffle-rows"
install -Dm644 packaging/linux/unshuffle-rows.desktop "$stage/usr/share/applications/unshuffle-rows.desktop"
install -Dm644 assets/unshuffle.png "$stage/usr/share/icons/hicolor/256x256/apps/unshuffle-rows.png"
doc="$stage/usr/share/doc/unshuffle-rows"
samples="$stage/usr/share/unshuffle-rows/examples"
install -d "$samples" "$doc" "$stage/DEBIAN"
install -m644 examples/current.csv examples/reference.csv examples/smart.csv "$samples"
# Minimal Ubuntu installations can filter all other files under /usr/share/doc.
{
    printf 'Source Sans 3\n'
    cat assets/fonts/source-sans-LICENSE.md
    printf '\nSource Serif 4\n'
    cat assets/fonts/source-serif-LICENSE.md
} > "$doc/copyright"

cat > "$stage/DEBIAN/control" <<EOF
Package: unshuffle-rows
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Cantarero8 <cantarero8@users.noreply.github.com>
Installed-Size: $(du -sk "$stage/usr" | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libgl1, libegl1, libx11-6, libx11-xcb1, libxi6, libxcursor1, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-cursor0, libwayland-egl1, xdg-desktop-portal
Recommends: xdg-desktop-portal-gtk | xdg-desktop-portal-backend
Description: Review and recover misplaced spreadsheet values
 Match values using related columns or a trusted reference file.
 Review exchanges in a local CSV or XLSX table and export a verified
 workbook with a change log.
EOF

dpkg-deb --root-owner-group -Zgzip -z6 --build "$stage" "target/installers/unshuffle-rows_${version}_amd64.deb"
