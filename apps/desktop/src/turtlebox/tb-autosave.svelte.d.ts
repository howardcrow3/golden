// Types for svelte/tb-autosave.svelte.js.
import type { SaveState } from './tb-autosave.js';
export type { SaveState } from './tb-autosave.js';
export const AUTOSAVE_DELAY: number;
export function saveStateText(state: SaveState): string;
export class Autosave {
  constructor(save: () => Promise<void | boolean>, opts?: { delay?: number; draft?: boolean });
  state: SaveState;
  error: string;
  schedule(now?: boolean): void;
  flush(): Promise<void>;
  draft(): void;
  readonly pending: boolean;
}
