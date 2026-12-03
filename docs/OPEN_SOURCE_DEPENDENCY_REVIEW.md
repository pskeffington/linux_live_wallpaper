# Open source dependency review

Reviewed the project manifest and lockfile at the audited revision. No proprietary dependency was identified in the declared application stack.

The native requirements are GTK 4 (LGPL-2.1-or-later), GTK4 Layer Shell (MIT), and WebKitGTK 6.0. WebKitGTK is open source and its Arch package includes components under multiple licenses, including GPL, LGPL, MIT, BSD, MPL, and others. Review the package's complete license list before redistributing a bundled build.

Cargo.lock records 103 registry packages. The registry metadata provides SPDX license expressions for published crates, but the repository does not yet carry a generated license inventory or license texts for those transitive crates. A complete redistribution audit should generate and check in a versioned inventory and verify bundled notices.

The application is MIT-licensed. This review did not identify closed-source components in its declared dependencies. It does not certify every optional plugin or package installed on a target desktop.
