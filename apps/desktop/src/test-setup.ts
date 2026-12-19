import { goTo } from "./lib/goTo";
import { setGoHandler } from "./turtlebox/tb-go.js";

// Empty-state links (TbGoLink) use Golden's goTo in tests too, as main.ts sets up in the app.
setGoHandler(goTo);

// jsdom has no Web Animations, which Svelte's slide and flip use (the card list, folding sections): finish them at once.
Element.prototype.animate ??= function () {
  const a = { onfinish: null as null | (() => void), cancel() {}, finish() {}, play() {}, pause() {}, currentTime: 0, finished: Promise.resolve() };
  queueMicrotask(() => a.onfinish?.());
  return a as unknown as Animation;
};

// The category pickers share one loaded list and remember recent picks: start each test fresh.
import { beforeEach } from "vitest";
import { resetPickerItems } from "./lib/categoryPicker.svelte";
beforeEach(() => {
  resetPickerItems();
  try {
    localStorage.removeItem("golden.categoryPicker.recent");
  } catch {
    /* no storage */
  }
});
