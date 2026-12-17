import { maskAmountText } from "./money";

/**
 * While on, masks every dollar figure written anywhere inside the node: sentences from the
 * engine, chart axis labels and anything formatted outside formatCents. The screens are rebuilt
 * when Hide amounts turns off, so the real figures come back without keeping copies here.
 */
export function maskAmounts(node: HTMLElement, on: boolean) {
  let observer: MutationObserver | null = null;
  const maskText = (t: Text) => {
    const next = maskAmountText(t.data);
    if (next !== t.data) t.data = next;
  };
  const maskTree = (root: Node) => {
    if (root.nodeType === Node.TEXT_NODE) return maskText(root as Text);
    const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) maskText(n as Text);
  };
  const start = () => {
    maskTree(node);
    observer = new MutationObserver((records) => {
      for (const r of records) {
        if (r.type === "characterData") maskText(r.target as Text);
        else r.addedNodes.forEach(maskTree);
      }
    });
    observer.observe(node, { subtree: true, childList: true, characterData: true });
  };
  const stop = () => {
    observer?.disconnect();
    observer = null;
  };
  if (on) start();
  return {
    update(next: boolean) {
      if (next && !observer) start();
      else if (!next) stop();
    },
    destroy: stop,
  };
}
