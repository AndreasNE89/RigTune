# Security Policy

## Threat Model & Guardrails

RigTune intentionally interacts with Windows Registry, Power Plans, Display Modes, and Appx packages. To keep users safe:

- **Least privilege:** All hardware scanning executes as a Standard User without elevation.
- **No arbitrary shell execution from UI:** Only typed Rust Tauri commands with strict parameter validation and single-quote escaping are exposed.
- **Protected Windows packages:** Core OS/security packages (`Microsoft.SecHealthUI`, `Microsoft.WindowsStore`, `Microsoft.DesktopAppInstaller`, etc.) are hard-blocked from removal in Rust (`src-tauri/src/debloat/appx.rs`).
- **URL allowlist:** External links opened by the app only allow `https://`, `http://`, and `ms-settings:` schemes.
- **No telemetry:** RigTune never phones home or transmits hardware inventory anywhere.

## Reporting a Vulnerability

Please open a private security advisory on GitHub or contact the maintainers directly rather than posting exploit details publicly.
