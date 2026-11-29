import type { SideFilter } from "./api";

const KEY = "golden.sideView";

/** The Personal / Business / All choice on the money screens, remembered between visits. */
export function loadSideView(): SideFilter {
  try {
    const v = localStorage.getItem(KEY);
    return v === "personal" || v === "business" ? v : "all";
  } catch {
    return "all";
  }
}

export function saveSideView(v: SideFilter): void {
  try {
    localStorage.setItem(KEY, v);
  } catch {
    /* private window: the choice just isn't remembered */
  }
}
