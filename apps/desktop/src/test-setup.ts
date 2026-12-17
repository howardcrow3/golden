// jsdom has no Web Animations, which Svelte's slide and flip use (the card list, folding sections): finish them at once.
Element.prototype.animate ??= function () {
  const a = { onfinish: null as null | (() => void), cancel() {}, finish() {}, play() {}, pause() {}, currentTime: 0, finished: Promise.resolve() };
  queueMicrotask(() => a.onfinish?.());
  return a as unknown as Animation;
};
