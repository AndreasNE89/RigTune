import { describe, expect, it } from "vitest";
import {
  applyPreset,
  applyTweaks,
  formatGhz,
  formatVramGb,
  pollLiveTelemetry,
  scanSystem,
  scoreColorClass,
  setDisplayRefresh,
  severityRank,
} from "./api";

describe("RigTune API & formatting helpers", () => {
  it("formats VRAM accurately for GB and MB", () => {
    expect(formatVramGb(16303)).toBe("15.9 GB");
    expect(formatVramGb(512)).toBe("512 MB");
  });

  it("formats CPU frequencies cleanly in GHz", () => {
    expect(formatGhz(4820)).toBe("4.82 GHz");
    expect(formatGhz(0)).toBe("—");
  });

  it("ranks severities from critical to optimal", () => {
    expect(severityRank("critical")).toBeLessThan(severityRank("warning"));
    expect(severityRank("warning")).toBeLessThan(severityRank("info"));
    expect(severityRank("info")).toBeLessThan(severityRank("optimal"));
  });

  it("returns semantic score color classes", () => {
    expect(scoreColorClass(95)).toContain("emerald");
    expect(scoreColorClass(80)).toContain("sky");
    expect(scoreColorClass(60)).toContain("amber");
    expect(scoreColorClass(40)).toContain("rose");
  });

  it("runs dry-run tweak simulation without mutating state", async () => {
    const before = await scanSystem();
    const res = await applyTweaks(["disable_advertising_id"], true, true);
    expect(res.success).toBe(true);
    expect(res.dryRun).toBe(true);
    expect(res.backupId).toBeNull();
    expect(res.errors).toEqual([]);
    const after = await scanSystem();
    expect(after.debloat.appliedTweakCount).toBe(before.debloat.appliedTweakCount);
  });

  it("simulates safe preset in preview mode", async () => {
    const res = await applyPreset("recommended", true);
    expect(res.success).toBe(true);
    expect(res.dryRun).toBe(true);
  });

  it("supports two-step display refresh test and persist modes", async () => {
    const report = await scanSystem();
    const display = report.displays[0];
    const dryRes = await setDisplayRefresh(display.deviceName, display.maxSupportedHz, false, true);
    expect(dryRes.success).toBe(true);
    expect(dryRes.dryRun).toBe(true);
    expect(dryRes.previousHz).toBe(display.currentHz);
  });

  it("polls live CPU and GPU telemetry snapshots", async () => {
    const snap = await pollLiveTelemetry(4400, 12);
    expect(snap.cpuAverageMhz).toBeGreaterThan(0);
    expect(snap.cpuPeakMhz).toBeGreaterThanOrEqual(4400);
    expect(snap.coreClocksMhz.length).toBeGreaterThan(0);
  });
});
