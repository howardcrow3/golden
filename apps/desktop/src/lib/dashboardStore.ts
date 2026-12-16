// Loads and saves the Overview layout in Golden's database, falling back to the defaults.
import { resolveInvoke, type Invoke } from "./api";
import { fromOldLayout, normalize, type DashboardLayout } from "./dashboard";

const OLD_KEY = "golden.overview.layout";

export async function loadDashboard(invoke?: Invoke): Promise<DashboardLayout> {
  let saved: Partial<DashboardLayout> | null = null;
  try {
    saved = (await (await resolveInvoke(invoke))("dashboard_layout")) as DashboardLayout;
  } catch {
    saved = null;
  }
  if (saved?.widgets?.length) return normalize(saved);
  // First run of the new dashboard: carry over the old card list once.
  try {
    const old = fromOldLayout(JSON.parse(localStorage.getItem(OLD_KEY) ?? "null"));
    if (old) return normalize(old);
  } catch {
    /* ignore */
  }
  return normalize(null);
}

export async function saveDashboard(l: DashboardLayout, invoke?: Invoke): Promise<void> {
  await (await resolveInvoke(invoke))("save_dashboard_layout", { layout: l });
  try {
    localStorage.removeItem(OLD_KEY);
  } catch {
    /* ignore */
  }
}
