// One autosave for every form, shared from turtlebox-ui (docs/DATA-ENTRY.md): typing saves about
// 0.6 s after the last change, choices save at once, saves never overlap, and closing flushes.
export { Autosave, AUTOSAVE_DELAY, saveStateText } from "../turtlebox/tb-autosave.svelte.js";
export type { SaveState } from "../turtlebox/tb-autosave.js";
