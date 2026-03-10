import { invoke } from "@tauri-apps/api/core";

interface SoftwareInventory {
  programs: UnifiedProgram[];
  machine_id: string;
  scan_metadata: {
    timestamp: string;
    total_detected: number;
  };
}

interface UnifiedProgram {
  id: string;
  name: string;
  version: string | null;
  publisher: string | null;
  confidence: "Low" | "Medium" | "High";
  uninstall_commands: string[];
}

interface DiskInfo {
  name: string;
  file_system: string;
  type_: "HDD" | "SSD" | "Unknown";
  total_space_bytes: number;
  available_space_bytes: number;
  health_tier: "Good" | "Warning" | "Critical" | "Unknown";
}

interface SystemStats {
  cpu_usage_percent: number;
  used_memory_bytes: number;
  total_memory_bytes: number;
}

interface CleanupTarget {
  name: string;
  path: string;
  size_bytes: number;
  file_count: number;
}

interface CleanupResult {
  bytes_reclaimed: number;
  files_deleted: number;
  errors: string[];
}

let currentCleanupTargets: CleanupTarget[] = [];
let isVaultInitialized = false;

async function updateDashboard() {
  try {
    const health: DiskInfo[] = await invoke("get_storage_health");
    if (health.length > 0) {
      const primary = health[0];
      const healthEl = document.getElementById("storage-health");
      if (healthEl) {
        healthEl.textContent = primary.health_tier;
        healthEl.style.color = primary.health_tier === "Good" ? "var(--accent-color)" : "#ff5555";
      }

      const freeGb = (primary.available_space_bytes / (1024 ** 3)).toFixed(1);
      const totalGb = (primary.total_space_bytes / (1024 ** 3)).toFixed(1);
      const spaceEl = document.getElementById("drive-space");
      if (spaceEl) spaceEl.textContent = `${freeGb} GB free of ${totalGb} GB`;

      const progressEl = document.getElementById("drive-progress") as HTMLElement;
      if (progressEl) {
        const usedPercent = 100 - (primary.available_space_bytes / primary.total_space_bytes) * 100;
        progressEl.style.width = `${usedPercent}%`;
      }
    }
  } catch (err) {
    console.error("Failed to fetch storage health:", err);
  }
}

async function refreshStats() {
  try {
    const stats: SystemStats = await invoke("get_system_stats");

    // Update CPU
    const cpuUsageEl = document.getElementById("cpu-usage");
    const cpuProgressEl = document.getElementById("cpu-progress") as HTMLElement;
    if (cpuUsageEl) cpuUsageEl.textContent = `${stats.cpu_usage_percent.toFixed(1)}%`;
    if (cpuProgressEl) cpuProgressEl.style.width = `${stats.cpu_usage_percent}%`;

    // Update RAM
    const usedGb = (stats.used_memory_bytes / (1024 ** 3)).toFixed(1);
    const totalGb = (stats.total_memory_bytes / (1024 ** 3)).toFixed(1);
    const ramUsageEl = document.getElementById("ram-usage");
    const ramProgressEl = document.getElementById("ram-progress") as HTMLElement;

    if (ramUsageEl) ramUsageEl.textContent = `${usedGb} / ${totalGb} GB`;
    if (ramProgressEl) {
      const ramPercent = (stats.used_memory_bytes / stats.total_memory_bytes) * 100;
      ramProgressEl.style.width = `${ramPercent}%`;
    }
  } catch (err) {
    console.error("Failed to fetch system stats:", err);
  }
}

async function scanSoftware() {
  const btn = document.getElementById("btn-scan-software") as HTMLButtonElement;
  const statusEl = document.getElementById("status-display");
  const countEl = document.getElementById("software-count");

  if (btn) btn.disabled = true;
  if (statusEl) statusEl.textContent = "⚙️ Scanning Windows registry and WMI components...";

  try {
    const inventory: SoftwareInventory = await invoke("scan_installed_software");
    if (countEl) countEl.textContent = inventory.programs.length.toString();
    if (statusEl) statusEl.textContent = `✅ Scan complete. Found ${inventory.programs.length} applications.`;

    renderSoftwareList(inventory.programs);

    // Auto-save if vault is ready
    if (isVaultInitialized) {
      await invoke("save_inventory");
      console.log("Inventory auto-saved.");
    }
  } catch (err) {
    if (statusEl) {
      statusEl.textContent = "❌ Error: " + err;
      statusEl.style.color = "#ff5555";
    }
  } finally {
    if (btn) btn.disabled = false;
  }
}

async function analyzeCleanup() {
  const btn = document.getElementById("btn-analyze-cleanup") as HTMLButtonElement;
  const runBtn = document.getElementById("btn-run-cleanup") as HTMLButtonElement;
  const sizeEl = document.getElementById("cleanup-size");
  const statusEl = document.getElementById("status-display");

  if (btn) btn.disabled = true;
  if (statusEl) statusEl.textContent = "🔍 Analyzing temporary files and caches...";

  try {
    const targets: CleanupTarget[] = await invoke("get_cleanup_targets");
    currentCleanupTargets = targets;

    const totalBytes = targets.reduce((acc, t) => acc + t.size_bytes, 0);
    const totalMb = (totalBytes / (1024 * 1024)).toFixed(1);

    if (sizeEl) sizeEl.textContent = `${totalMb} MB`;
    if (statusEl) statusEl.textContent = `🧹 Found ${totalMb} MB of junk files ready for cleanup.`;

    if (runBtn) runBtn.style.display = "inline-block";
  } catch (err) {
    console.error("Analysis failed:", err);
  } finally {
    if (btn) btn.disabled = false;
  }
}

async function runCleanup() {
  const btn = document.getElementById("btn-run-cleanup") as HTMLButtonElement;
  const statusEl = document.getElementById("status-display");
  const sizeEl = document.getElementById("cleanup-size");

  if (!confirm("Are you sure you want to delete these temporary files?")) return;

  if (btn) btn.disabled = true;
  if (statusEl) statusEl.textContent = "⚡ Cleaning system junk...";

  try {
    const paths = currentCleanupTargets.map(t => t.path);
    const result: CleanupResult = await invoke("perform_cleanup", { paths });

    const reclaimedMb = (result.bytes_reclaimed / (1024 * 1024)).toFixed(1);
    if (statusEl) statusEl.textContent = `✨ Successfully reclaimed ${reclaimedMb} MB across ${result.files_deleted} files.`;
    if (sizeEl) sizeEl.textContent = "0 MB";
    if (btn) btn.style.display = "none";

    updateDashboard(); // Update disk space
  } catch (err) {
    if (statusEl) statusEl.textContent = "❌ Cleanup failed: " + err;
  } finally {
    if (btn) btn.disabled = false;
  }
}

async function uninstallApplication(progName: string, uninstallString: string) {
  if (!uninstallString) {
    alert("No uninstaller found for this application.");
    return;
  }

  if (!confirm(`Are you sure you want to uninstall ${progName}?`)) return;

  const statusEl = document.getElementById("status-display");
  if (statusEl) statusEl.textContent = `🛠️ Launching uninstaller for ${progName}...`;

  try {
    await invoke("run_uninstall", { uninstallString });
    if (statusEl) statusEl.textContent = `✅ Uninstaller for ${progName} completed. Refresh to update list.`;
  } catch (err) {
    if (statusEl) statusEl.textContent = `❌ Uninstall error: ${err}`;
  }
}

function renderSoftwareList(programs: UnifiedProgram[]) {
  const container = document.getElementById("results-table-container");
  const body = document.getElementById("software-list-body");

  if (container) container.style.display = "block";
  if (body) {
    body.innerHTML = "";
    programs.slice(0, 50).forEach(prog => {
      const row = document.createElement("tr");

      const actionBtn = document.createElement("button");
      actionBtn.className = "btn btn-outline";
      actionBtn.style.padding = "0.25rem 0.75rem";
      actionBtn.style.fontSize = "0.8rem";
      actionBtn.textContent = "Uninstall";

      const uninstallStr = prog.uninstall_commands?.[0] || "";
      actionBtn.onclick = () => uninstallApplication(prog.name, uninstallStr);

      const nameTd = document.createElement("td");
      nameTd.textContent = prog.name;

      const verTd = document.createElement("td");
      verTd.textContent = prog.version || "N/A";

      const actionTd = document.createElement("td");
      actionTd.appendChild(actionBtn);

      row.appendChild(nameTd);
      row.appendChild(verTd);
      row.appendChild(actionTd);
      body.appendChild(row);
    });
  }
}

async function initializeVaultOnStartup() {
  // In a real app, we'd ask for a password. For this demo, we'll use a fixed one to show persistence.
  const demoPassword = "BrimCleanup-Demo-Password";
  const demoSalt = "BrimSalt12345678"; // 16 bytes for Argon2

  try {
    await invoke("init_vault", { password: demoPassword, salt: demoSalt });
    isVaultInitialized = true;
    console.log("Vault initialized.");

    // Try to load existing inventory
    try {
      const inventory: SoftwareInventory = await invoke("load_inventory");
      console.log("Loaded persisted inventory:", inventory);
      const countEl = document.getElementById("software-count");
      if (countEl) countEl.textContent = inventory.programs.length.toString();
      renderSoftwareList(inventory.programs);

      const statusEl = document.getElementById("status-display");
      if (statusEl) statusEl.textContent = "📂 Restored previous scan results from encrypted vault.";
    } catch (e) {
      console.log("No persisted inventory found.");
    }
  } catch (err) {
    console.error("Vault initialization failed:", err);
  }
}

window.addEventListener("DOMContentLoaded", () => {
  document.getElementById("btn-scan-software")?.addEventListener("click", scanSoftware);
  document.getElementById("btn-analyze-cleanup")?.addEventListener("click", analyzeCleanup);
  document.getElementById("btn-run-cleanup")?.addEventListener("click", runCleanup);

  // Start periodic stats
  setInterval(refreshStats, 2000);
  refreshStats();

  // Initial health check
  updateDashboard();

  // Initialize vault and attempt to load data
  initializeVaultOnStartup();
});
