# RigTune

**Open-source Windows 10/11 hardware frequency optimizer, driver auditor, and safe debloater — wrapped in a modern native desktop UI.**

Built with **Tauri v2 (Rust)** + **React 19 + TypeScript + Tailwind CSS**, RigTune uses Windows WebView2 and direct Win32/DXGI/CIM APIs for a tiny footprint (~8 MB binary, zero Electron bloat) and zero snake oil.

## Why RigTune?

Most Windows "optimizers" either blindly break Windows services with opaque scripts or ignore the biggest real-world performance bottlenecks sitting right in front of users:

1. **Hardware Frequency & Bandwidth Auditing (Live Win32/DXGI/SMBIOS/PCIe):**
   - **RAM XMP / EXPO Verification:** Reads SMBIOS `ConfiguredClockSpeed` vs JEDEC speed *and* decodes real-world DIMM part numbers (Kingston Fury, Corsair Vengeance/Dominator, G.Skill Trident/Ripjaws/Flare, Crucial Pro, TeamGroup, Patriot, ADATA, Lexar) to catch RAM stuck at 2133/4800 MT/s — complete with a **motherboard-specific BIOS walkthrough** (ASUS, MSI, Gigabyte, ASRock, etc.).
   - **CPU Clocks & Architecture-Aware Power Policy:** Samples live per-core frequencies via `CallNtPowerInformation(ProcessorInformation)`, flags AC Maximum Processor State `< 100%` (which disables Turbo/Precision Boost), and knows that **Dual-CCD AMD Ryzen X3D** CPUs (`7900X3D`, `7950X3D`, `9900X3D`, `9950X3D`) require the **Balanced** power plan + Game Mode + AMD 3D V-Cache Optimizer for proper CCD core parking.
   - **GPU Clocks, Real >4GB VRAM & PCIe Lane Matrix:** Queries **DXGI** for accurate dedicated VRAM, reads live NVIDIA clocks/temps when available, checks HAGS, and inspects **`DEVPKEY_PciDevice_*` PCIe negotiated link speed & lane width** to catch GPUs inadvertently running at `x8` or `x4` due to M.2 lane sharing or slot placement.
   - **Display Refresh Rate Audit & 1-Click Fix:** Enumerates all Win32 display modes (`EnumDisplaySettingsW`) to flag 144Hz/165Hz/240Hz monitors stuck at 60Hz, and applies verified modes via `ChangeDisplaySettingsExW` (pre-validated with `CDS_TEST`).
   - **Storage Health & SSD TRIM:** Checks NVMe/SATA bus type, health, firmware, low free-space SSD SLC cache degradation, and NTFS/ReFS TRIM (`DisableDeleteNotify`).

2. **Drivers & UEFI Firmware Center:**
   - Scans signed hardware drivers across GPU, Chipset, Network, Audio, Storage, Bluetooth, and BIOS/UEFI.
   - Highlights **Device Manager error codes** (`ConfigManagerErrorCode != 0`) and generic Microsoft Basic drivers.
   - Translates NVIDIA WDDM versions (e.g., `32.0.16.2147` → `621.47`).
   - Provides on-demand **Windows Update Driver scanning** (`Microsoft.Update.Session`), **Winget hardware-tool upgrade scanning**, and tailored links directly to official vendor portals (NVIDIA, AMD, Intel, and your exact motherboard model).

3. **Safe, Reversible Windows Debloat & Cleanup:**
   - Curated presets (**Recommended Safe**, **Gaming & Low Latency**, **Privacy Hardened**) plus granular per-tweak toggles showing exact Registry paths before applying.
   - **Protected Core Guardrail:** Microsoft Store, Defender, WebView2, Terminal, Calculator, Photos, and media codecs are strictly blocked from removal.
   - **Non-Destructive Startup Manager** (`StartupApproved\Run`) and safe Temp/DirectX cache cleanup.

4. **Safety First:**
   - **Dry-Run Simulation Mode** previews every operation without modifying Windows.
   - **Automatic JSON Rollback Snapshots** saved to `%LOCALAPPDATA%\RigTune\backups\` before every registry or power-plan change — with 1-click rollback.
   - **Native Windows System Restore Point** creation and Markdown/JSON report export.
   - **Zero UAC Nagging:** Full hardware & driver scanning runs as a Standard User; elevation is only requested for HKLM / system-wide changes.

## Headless CLI Included

RigTune also builds `rigtune-cli` for power users, scripts, and CI diagnostics:

```powershell
rigtune-cli summary   # Concise hardware, score, and recommendation overview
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
