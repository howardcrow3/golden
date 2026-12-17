import { onDestroy } from "svelte";

/**
 * Saves a form on its own a moment after typing stops, and straight away when the screen
 * closes, so there is no Save button to miss. Create it while a component starts.
 *
 * `read` returns the form as text (or null before it has loaded); `write` saves it and throws
 * with a plain message when a value isn't finished or right, which is shown until it is fixed.
 * Call `loaded()` after (re)loading the form from storage so that load is not saved back.
 * `write` returns "reloaded" when it refilled the form from what was saved.
 */
export class Autosave {
  /** "" before any change, then "saving", "saved" or "waiting" (not saved: see `message`). */
  status = $state<"" | "saving" | "saved" | "waiting">("");
  message = $state("");
  #saved: string | null = null;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #running: Promise<void> | null = null;
  #read: () => string | null;
  #write: () => Promise<void | "reloaded">;
  #delay: number;

  constructor(read: () => string | null, write: () => Promise<void | "reloaded">, delay = 600) {
    this.#read = read;
    this.#write = write;
    this.#delay = delay;
    $effect(() => {
      const now = this.#read();
      if (now === null) return;
      if (this.#saved === null) {
        this.#saved = now;
        return;
      }
      if (now === this.#saved) return;
      clearTimeout(this.#timer);
      this.#timer = setTimeout(() => void this.flush(), this.#delay);
    });
    onDestroy(() => {
      clearTimeout(this.#timer);
      if (this.dirty) void this.flush();
    });
  }

  get dirty(): boolean {
    const now = this.#read();
    return now !== null && this.#saved !== null && now !== this.#saved;
  }

  /** The form was just read from storage: that is what is saved now. */
  loaded(): void {
    this.#saved = this.#read();
  }

  /** Save now if anything changed (one save at a time). */
  async flush(): Promise<void> {
    clearTimeout(this.#timer);
    while (this.#running) await this.#running;
    const now = this.#read();
    if (now === null || now === this.#saved) return;
    this.status = "saving";
    this.#running = (async () => {
      try {
        const r = await this.#write();
        this.#saved = r === "reloaded" ? this.#read() : now;
        this.status = "saved";
        this.message = "";
      } catch (e) {
        this.status = "waiting";
        this.message = e instanceof Error ? e.message : String(e);
      }
    })();
    await this.#running;
    this.#running = null;
  }
}
