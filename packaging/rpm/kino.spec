# Packages a kino binary that was built beforehand:
#   rpmbuild -bb packaging/rpm/kino.spec --define "_kino_root $PWD" --define "_kino_version 0.1.0"
Name:           kino
Version:        %{_kino_version}
Release:        1
Summary:        Native Jellyfin client
License:        Apache-2.0
URL:            https://github.com/c1ht/kino
ExclusiveArch:  x86_64
# libmpv.so.2 is a file dependency, so the same package works on Fedora
# (mpv-libs) and openSUSE (libmpv2).
Requires:       libmpv.so.2()(64bit)
AutoReqProv:    yes

%description
Kino is a fast, native desktop client for Jellyfin media servers, written in
Rust with egui and libmpv. It direct-plays every container and codec mpv
understands, so the server never has to transcode.

%global debug_package %{nil}
%global __strip /bin/true

%install
install -Dm755 %{_kino_root}/target/release/kino %{buildroot}%{_bindir}/kino
install -Dm644 %{_kino_root}/packaging/kino.desktop %{buildroot}%{_datadir}/applications/kino.desktop
install -Dm644 %{_kino_root}/assets/icons/kino-icon-dark.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/kino.svg
install -Dm644 %{_kino_root}/LICENSE %{buildroot}%{_licensedir}/%{name}/LICENSE

%files
%{_bindir}/kino
%{_datadir}/applications/kino.desktop
%{_datadir}/icons/hicolor/scalable/apps/kino.svg
%license %{_licensedir}/%{name}/LICENSE
