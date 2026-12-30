# RigTune

**Open-source Windows 10/11 hardware frequency optimizer, driver auditor, and safe debloater — wrapped in a modern native desktop UI.**

Built with **Tauri v2 (Rust)** + **React 19 + TypeScript + Tailwind CSS**, RigTune uses Windows WebView2 and direct Win32/DXGI/CIM APIs for a tiny footprint (~8 MB binary, zero Electron bloat) and zero snake oil.

## Why RigTune?

Most Windows "optimizers" either blindly break Windows services with opaque scripts or ignore the biggest real-world performance bottlenecks sitting right in front of users:

1. **Hardware Frequency & Bandwidth Auditing (Live Win32/DXGI/SMBIOS/PCIe):**
   - **RAM XMP / EXPO & Dual-Channel Slot Verification:** Reads SMBIOS `ConfiguredClockSpeed` vs JEDEC speed, verifies DIMM `BankLabel` channel placement (flagging same-channel mis-slotting), *and* decodes real-world DIMM part numbers (Kingston Fury, Corsair Vengeance/Dominator, G.Skill Trident/Ripjaws/Flare, Crucial Pro, TeamGroup, Patriot, ADATA, Lexar) — complete with a **motherboard-specific BIOS walkthrough** (ASUS, MSI, Gigabyte, ASRock, etc.).
   - **Live CPPC Boost Clocks & Architecture-Aware Power Policy:** Computes real turbo/boost clocks from Windows Processor Performance Counters (`% Processor Performance` × base clock) with an optional 2-second live telemetry toggle, reads AC Min/Max Processor State via locale-independent Win32 Power APIs (`PowerGetActiveScheme` / `PowerReadACValueIndex`), and knows that **Dual-CCD AMD Ryzen X3D** CPUs (`7900X3D`, `7950X3D`, `9900X3D`, `9950X3D`) require the **Balanced** power plan + Game Mode + AMD 3D V-Cache Optimizer for proper CCD core parking.
   - **GPU Clocks, Real >4GB VRAM & PCIe Lane Matrix:** Queries **DXGI** for accurate dedicated VRAM, reads live NVIDIA clocks/temps when available, checks HAGS, and inspects **`DEVPKEY_PciDevice_*` PCIe negotiated link speed & lane width** to catch GPUs inadvertently running at `x8` or `x4` due to M.2 lane sharing or slot placement.
   - **Display Refresh Rate Audit & 15-Second Safe Revert Confirmation:** Enumerates all Win32 display modes (`EnumDisplaySettingsW`) to flag 144Hz/165Hz/240Hz monitors stuck at 60Hz, applies verified modes temporarily first (`ChangeDisplaySettingsExW`), and automatically reverts after 15 seconds unless confirmed.
   - **Storage Health, NVMe PCIe Lanes & SSD TRIM:** Checks NVMe/SATA bus type, NVMe PCIe Gen/Lane negotiation via native `CfgMgr32`, health, firmware, low free-space SSD SLC cache degradation, and NTFS/ReFS TRIM (`DisableDeleteNotify`).

2. **Drivers & UEFI Firmware Center:**
   - Scans signed hardware drivers across GPU, Chipset, Network, Audio, Storage, Bluetooth, and BIOS/UEFI.
   - Highlights **Device Manager error codes** (`ConfigManagerErrorCode != 0`) and generic Microsoft Basic drivers.
   - Translates NVIDIA WDDM versions (e.g., `32.0.16.2147` → `621.47`).
   - Provides on-demand **Windows Update Driver scanning** (`Microsoft.Update.Session`), **Winget hardware-tool upgrade scanning**, and tailored links directly to official vendor portals (NVIDIA, AMD, Intel, and your exact motherboard model).

3. **Windows Bloat Software Finder & Safe Debloat:**
   - **Full Win32 + Microsoft Store Software Scanner:** Inventories every installed desktop program (`HKLM`/`WOW6432Node`/`HKCU` Uninstall registry) and Microsoft Store (AppX) package, correlates live running background services, live process RAM usage, startup hooks, and disk size, and ranks apps with transparent `0–100` bloat scores and human-readable reasons (OEM suites like Armoury Crate/MSI Center/Dell/HP, trialware AV like McAfee/Norton, PUPs/cleaners, heavy background launchers/updaters).
   - **Safe Official Uninstaller Execution:** Runs `Remove-AppxPackage` or the app's authoritative `UninstallString` (normalizing `msiexec /I` to `/X` without invoking a shell), with Dry-Run preview and strict **Protected Core Guardrails** locking drivers, Visual C++/.NET runtimes, Defender, Store, WebView2, and core Windows apps.
   - Curated debloat presets (**Recommended Safe**, **Gaming & Low Latency**, **Privacy Hardened**), granular per-tweak toggles, non-destructive Startup Manager (`StartupApproved\Run`), and safe Temp cleanup.

4. **Safety First:**
   - **Dry-Run Simulation Mode** previews every operation without modifying Windows.
   - **Automatic JSON Rollback Snapshots** saved to `%LOCALAPPDATA%\RigTune\backups\` (with automatic writable fallback) before every registry or power-plan change — with 1-click rollback and path-traversal validation.
   - **Strict WebView2 CSP** and **UCPD-safe Windows 11 policies** (uses official `HKLM\SOFTWARE\Policies\Microsoft\Dsh\AllowNewsAndInterests` instead of blocked `TaskbarDa` writes, and applies mouse acceleration changes immediately via `SystemParametersInfoW`).
   - **Native Windows System Restore Point** creation and Markdown/JSON report export.
   - **Zero UAC Nagging:** Full hardware & driver scanning runs as a Standard User; elevation is only requested for HKLM / system-wide changes.
   - **Note on Release Signing:** Public GitHub Releases should be Authenticode-signed (e.g., via [SignPath Foundation](https://signpath.org/) for open-source projects) to avoid Windows SmartScreen warnings on unsigned binaries.

## Headless CLI Included

RigTune also builds `rigtune-cli` for power users, scripts, and CI diagnostics:

```powershell
rigtune-cli summary   # Concise hardware, score, and recommendation overview
rigtune-cli bloat     # Full Win32 + Store bloat software finder report
rigtune-cli json      # Full structured JSON scan report
rigtune-cli markdown  # Shareable Markdown optimization report
```

## Development & Building

### Prerequisites
- Windows 10/11 (x64) with WebView2 Runtime (pre-installed on Windows 11)
- [Node.js 22+](https://nodejs.org/)
- [Rust 1.92+](https://rustup.rs/) with `x86_64-pc-windows-msvc` target & Visual Studio C++ Build Tools

### Commands

```powershell
# Install frontend dependencies
npm install

# Run frontend tests & typecheck
npm test
npm run build

# Run Rust backend unit tests
cd src-tauri
cargo test

# Run the live CLI scanner (read-only)
cargo run --bin rigtune-cli -- summary

# Launch desktop app in dev mode
cd ..
npm run tauri:dev

# Build release installer (.exe / .msi)
npm run tauri:build
```

## License

MIT License — see [LICENSE](LICENSE).
