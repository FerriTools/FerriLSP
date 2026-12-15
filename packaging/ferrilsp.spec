Name:           ferrilsp
Version:        %{version}
Release:        1%{?dist}
Summary:        FerriLSP — 13 Standalone Rust Language Servers + Interactive Desktop Studio
License:        MIT OR Apache-2.0
URL:            https://github.com/vguardiola/ferrilsp

%description
FerriLSP bundles 13 ultra-lightweight, 100% Safe Rust Language Server Protocol (LSP)
servers (TypeScript, YAML, Tailwind CSS, SQL, Bash, HTML, CSS, JSON, ESLint,
Dockerfile, Markdown, XML, Laravel/Blade) along with the FerriLSP Desktop Studio.

%install
mkdir -p %{buildroot}%{_bindir}
mkdir -p %{buildroot}%{_datadir}/applications
mkdir -p %{buildroot}%{_datadir}/icons/hicolor/256x256/apps
install -m 755 %{_sourcedir}/bin/* %{buildroot}%{_bindir}/
install -m 644 %{_sourcedir}/ferrilsp.desktop %{buildroot}%{_datadir}/applications/ferrilsp.desktop
install -m 644 %{_sourcedir}/ferrilsp.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/ferrilsp.png

%files
%{_bindir}/ferrilsp
%{_bindir}/*-lsp-rust
%{_datadir}/applications/ferrilsp.desktop
%{_datadir}/icons/hicolor/256x256/apps/ferrilsp.png
