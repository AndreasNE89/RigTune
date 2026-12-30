import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ActionToast } from "@/components/ActionToast";
import { DisplayConfirmModal } from "@/components/DisplayConfirmModal";
import { createBrowserPreviewReport } from "@/lib/demoSnapshot";
import { BloatFinderPage } from "@/pages/BloatFinderPage";
import { DebloatPage } from "@/pages/DebloatPage";
import { OverviewPage } from "@/pages/OverviewPage";
import type { ActionResult } from "@/types/system";

// Tell React 19 this test environment supports act()
(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  container = document.createElement("div");
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => {
    root.unmount();
  });
  container.remove();
  vi.useRealTimers();
});

describe("ActionToast", () => {
  it("renders errors prominently above full non-truncated details", () => {
    const onElevate = vi.fn();
    const result: ActionResult = {
      success: false,
      dryRun: false,
      message: "Applied with errors — check details.",
      details: Array.from({ length: 10 }, (_, i) => `Operation ${i + 1} succeeded`),
      errors: ["Failed HKLM policy key: Access denied (Run as Administrator)"],
      backupId: "snap-20261230-140552",
      requiresReboot: false,
      requiresAdmin: true,
      previousHz: null,
    };

    act(() => {
      root.render(
        <ActionToast result={result} onDismiss={vi.fn()} onElevate={onElevate} />,
      );
    });

    const text = container.textContent ?? "";
    expect(text).toContain("Failed HKLM policy key: Access denied");
    expect(text).toContain("Operation 10 succeeded");
    expect(text).not.toContain("more operations");

    const errorPos = text.indexOf("Failed HKLM policy key");
    const detailPos = text.indexOf("Operation 1 succeeded");
    expect(errorPos).toBeLessThan(detailPos);

    const elevateBtn = Array.from(container.querySelectorAll("button")).find((b) =>
      b.textContent?.includes("Relaunch as Administrator"),
    );
    expect(elevateBtn).toBeTruthy();
    act(() => {
      elevateBtn?.click();
    });
    expect(onElevate).toHaveBeenCalledTimes(1);
  });
});

describe("DisplayConfirmModal", () => {
  it("counts down 15 seconds and automatically calls onRevert at zero", () => {
    vi.useFakeTimers();
    const onKeep = vi.fn();
    const onRevert = vi.fn();

    act(() => {
      root.render(
        <DisplayConfirmModal
          pending={{
            deviceName: "\\\\.\\DISPLAY1",
            friendlyName: "Primary Monitor",
            targetHz: 175,
            previousHz: 60,
          }}
          onKeep={onKeep}
          onRevert={onRevert}
        />,
      );
    });

    expect(container.textContent).toContain("15s");
    act(() => {
      vi.advanceTimersByTime(15_000);
    });
    expect(onRevert).toHaveBeenCalledTimes(1);
    expect(onKeep).not.toHaveBeenCalled();
  });

  it("calls onKeep immediately when Keep Changes is clicked", () => {
    const onKeep = vi.fn();
    const onRevert = vi.fn();

    act(() => {
      root.render(
        <DisplayConfirmModal
          pending={{
            deviceName: "\\\\.\\DISPLAY1",
            friendlyName: "Primary Monitor",
            targetHz: 175,
            previousHz: 60,
          }}
          onKeep={onKeep}
          onRevert={onRevert}
        />,
      );
    });

    const keepBtn = Array.from(container.querySelectorAll("button")).find((b) =>
      b.textContent?.includes("Keep Changes"),
    );
    act(() => {
      keepBtn?.click();
    });
    expect(onKeep).toHaveBeenCalledTimes(1);
    expect(onRevert).not.toHaveBeenCalled();
  });
});

describe("OverviewPage & DebloatPage", () => {
  it("disables recommendation action buttons while a mutation is in flight", () => {
    const report = createBrowserPreviewReport();
    act(() => {
      root.render(
        <OverviewPage
          report={report}
          busyActionId={report.recommendations[0]?.id ?? null}
          isMutating={true}
          onExecuteRecommendation={vi.fn()}
          onInspectCommand={vi.fn()}
          onNavigate={vi.fn()}
          onOpenBiosGuide={vi.fn()}
        />,
      );
    });

    const workingBtn = Array.from(container.querySelectorAll("button")).find((b) =>
      b.textContent?.includes("Working..."),
    );
    expect(workingBtn).toBeTruthy();
    expect(workingBtn?.disabled).toBe(true);
  });

  it("filters bloatware apps via search and surfaces cache caution notes", () => {
    const report = createBrowserPreviewReport();
    act(() => {
      root.render(
        <DebloatPage
          report={report}
          dryRun={true}
          isMutating={false}
          onApplyPreset={vi.fn()}
          onToggleTweak={vi.fn()}
          onRemoveAppx={vi.fn()}
          onToggleStartup={vi.fn()}
          onCleanCaches={vi.fn()}
          onInspectCommand={vi.fn()}
        />,
      );
    });

    // Switch to Apps tab and search for "News"
    const appsTab = Array.from(container.querySelectorAll("button")).find((b) =>
      b.textContent?.startsWith("Apps ("),
    );
    act(() => {
      appsTab?.click();
    });

    const searchInput = container.querySelector('input[placeholder="Search installed apps..."]') as HTMLInputElement;
    expect(searchInput).toBeTruthy();

    act(() => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
      setter?.call(searchInput, "News");
      searchInput.dispatchEvent(new Event("input", { bubbles: true }));
    });

    expect(container.textContent).toContain("Microsoft News");
    expect(container.textContent).not.toContain("Clipchamp");

    // Switch to Cache tab and verify DirectX shader caution & Admin access note
    const cacheTab = Array.from(container.querySelectorAll("button")).find((b) =>
      b.textContent?.startsWith("Cache ("),
    );
    act(() => {
      cacheTab?.click();
    });
    expect(container.textContent).toContain("brief shader-compilation stutter");
    expect(container.textContent).toContain("Admin required to scan");
  });
});

describe("BloatFinderPage", () => {
  it("filters by view, source, search and locks protected drivers", () => {
    const report = createBrowserPreviewReport();
    const onUninstall = vi.fn();

    act(() => {
      root.render(
        <BloatFinderPage
          report={report.debloat.bloatFinder}
          dryRun={true}
          isMutating={false}
          scanning={false}
          onRescanSoftware={vi.fn()}
          onUninstallSoftware={onUninstall}
          onRemoveStoreBatch={vi.fn()}
          onInspectCommand={vi.fn()}
          onOpenWindowsAppsSettings={vi.fn()}
        />,
      );
    });

    // Default "Bloat" view shows Armoury Crate and Clipchamp, hides Protected driver
    expect(container.textContent).toContain("ASUS Armoury Crate");
    expect(container.textContent).toContain("Microsoft Clipchamp");
    expect(container.textContent).not.toContain("NVIDIA Graphics Driver");

    // Filter source to Win32 only
    const win32Btn = Array.from(container.querySelectorAll("button")).find(
      (b) => b.textContent === "Win32",
    );
    act(() => {
      win32Btn?.click();
    });
    expect(container.textContent).toContain("ASUS Armoury Crate");
    expect(container.textContent).not.toContain("Microsoft Clipchamp");

    // Switch to All view and verify Protected core driver is locked
    const allBtn = Array.from(container.querySelectorAll("button")).find((b) =>
      b.textContent?.startsWith("All ("),
    );
    act(() => {
      allBtn?.click();
    });
    expect(container.textContent).toContain("NVIDIA Graphics Driver 621.47");
    expect(container.textContent).toContain("Protected");

    // Search for Armoury and click Simulate uninstall
    const searchInput = container.querySelector(
      'input[placeholder="Search app, publisher, service..."]',
    ) as HTMLInputElement;
    act(() => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
      setter?.call(searchInput, "Armoury");
      searchInput.dispatchEvent(new Event("input", { bubbles: true }));
    });
    const simBtn = Array.from(container.querySelectorAll("button")).find(
      (b) => b.textContent === "Simulate",
    );
    act(() => {
      simBtn?.click();
    });
    expect(onUninstall).toHaveBeenCalledTimes(1);
    expect(onUninstall.mock.calls[0][0].name).toBe("ASUS Armoury Crate");
  });
});
