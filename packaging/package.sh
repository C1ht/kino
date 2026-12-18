#!/bin/sh
# Package a built kino binary as a portable tarball and a Debian package.
#
#   packaging/package.sh <path/to/kino> <version> <outdir>
#
# Needs only POSIX tools plus tar, gzip, ar and objdump (binutils), so it runs on
# any distribution, with or without dpkg. The glibc requirement written into the
# .deb is read from the binary itself.
set -eu

bin=$1
version=$2
out=$3
root=$(cd "$(dirname "$0")/.." && pwd)

mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

glibc=$(objdump -T "$bin" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -Vu | tail -n1)
echo "kino $version needs glibc >= $glibc"

# Portable tarball
name="kino-$version-x86_64-linux"
mkdir -p "$work/$name"
install -m755 "$bin" "$work/$name/kino"
install -m644 "$root/packaging/kino.desktop" "$root/LICENSE" "$root/README.md" "$work/$name/"
install -m644 "$root/assets/icons/kino-icon-dark.svg" "$work/$name/kino.svg"
tar -C "$work" --owner=0 --group=0 -czf "$out/$name.tar.gz" "$name"

# Debian / Ubuntu package
deb="$work/deb"
mkdir -p "$deb/data/usr/bin" "$deb/data/usr/share/applications" "$deb/data/usr/share/icons/hicolor/scalable/apps" \
         "$deb/data/usr/share/doc/kino" "$deb/control"
install -m755 "$bin" "$deb/data/usr/bin/kino"
install -m644 "$root/packaging/kino.desktop" "$deb/data/usr/share/applications/kino.desktop"
install -m644 "$root/assets/icons/kino-icon-dark.svg" "$deb/data/usr/share/icons/hicolor/scalable/apps/kino.svg"
install -m644 "$root/LICENSE" "$deb/data/usr/share/doc/kino/copyright"
size=$(du -sk "$deb/data" | cut -f1)
cat > "$deb/control/control" <<EOF
Package: kino
Version: $version
Architecture: amd64
Maintainer: Kino developers <https://github.com/c1ht/kino>
Installed-Size: $size
Depends: libc6 (>= $glibc), libgcc-s1, libmpv2
Section: video
Priority: optional
Homepage: https://github.com/c1ht/kino
Description: Native Jellyfin client
 Kino is a fast, native desktop client for Jellyfin media servers, written in
 Rust with egui and libmpv. It direct-plays every container and codec mpv
 understands, so the server never has to transcode.
EOF
(cd "$deb/data" && find . -type f -exec md5sum {} + | sed 's| \./| |') > "$deb/control/md5sums"
printf '2.0\n' > "$deb/debian-binary"
tar -C "$deb/control" --owner=0 --group=0 -czf "$deb/control.tar.gz" .
tar -C "$deb/data" --owner=0 --group=0 -czf "$deb/data.tar.gz" .
rm -f "$out/kino_${version}_amd64.deb"
(cd "$deb" && ar rc "$out/kino_${version}_amd64.deb" debian-binary control.tar.gz data.tar.gz)

ls -l "$out"
