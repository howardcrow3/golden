// One autosave for every form (docs/DATA-ENTRY.md in turtlebox-ui): typing saves about 0.6 s after
// the last change, choices save at once, saves never overlap, and closing flushes what's waiting.
export type SaveState = "draft" | "idle" | "saving" | "saved" | "error";

export const AUTOSAVE_DELAY = 600;

export class Autosave {
  state = $state<SaveState>("idle");
  error = $state("");
  #save: () => Promise<void | boolean>;
  #delay: number;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #running: Promise<void> | null = null;
  #again = false;

  /** `save` may return false: nothing could be saved yet, so a new item stays a draft. */
  constructor(save: () => Promise<void | boolean>, opts: { delay?: number; draft?: boolean } = {}) {
    this.#save = save;
    this.#delay = opts.delay ?? AUTOSAVE_DELAY;
    if (opts.draft) this.state = "draft";
  }

  /** Something changed: save after the delay (or now, with `now`). */
  schedule(now = false) {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    if (now) void this.flush();
    else this.#timer = setTimeout(() => void this.flush(), this.#delay);
  }

  /** Save whatever is waiting now, after any save already running. */
  async flush(): Promise<void> {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    if (this.#running) {
      this.#again = true;
      return this.#running;
    }
    this.#running = (async () => {
      do {
        this.#again = false;
        this.state = "saving";
        try {
          const done = await this.#save();
          this.error = "";
          this.state = done === false ? "draft" : "saved";
        } catch (e) {
          this.error = e instanceof Error ? e.message : String(e);
          this.state = "error";
        }
      } while (this.#again);
    })();
    try {
      await this.#running;
    } finally {
      this.#running = null;
    }
  }

  /** Back to draft (a new item that isn't valid yet), dropping anything waiting. */
  draft() {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.state = "draft";
  }

  get pending(): boolean {
    return this.#timer !== undefined || this.#running !== null;
  }
}
