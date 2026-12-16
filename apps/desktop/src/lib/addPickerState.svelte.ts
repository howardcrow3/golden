import type { PickerKind } from "./addTiles";

/** Which picker is open, if any. App shows the one dialog; any screen can open it. */
export const picker = $state<{ open: PickerKind | null }>({ open: null });

export function openAddPicker(kind: PickerKind): void {
  picker.open = kind;
}
export function closeAddPicker(): void {
  picker.open = null;
}

/** Fired on window after the picker adds something, so open screens reload. */
export const ADDED_EVENT = "golden:accounts-changed";
export function announceAdded(): void {
  window.dispatchEvent(new CustomEvent(ADDED_EVENT));
}
/** Run `fn` whenever the picker adds something. Returns a stop function. */
export function onAdded(fn: () => void): () => void {
  window.addEventListener(ADDED_EVENT, fn);
  return () => window.removeEventListener(ADDED_EVENT, fn);
}
