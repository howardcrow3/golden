<script lang="ts">
  import { markFor } from "./logos";

  // A small round logo for an account, bill, subscription or merchant. The name is shown beside it,
  // so the circle is decorative. `src` is a logo image the person allowed (Plaid's institution logo
  // or one downloaded with Company logos on); without one, or if it fails to load, the circle shows
  // the company's initial in its brand colour, or a colour picked from the name.
  let { name, src = null, size = 28 }: { name: string | null | undefined; src?: string | null; size?: number } = $props();
  let mark = $derived(markFor(name));
  let failed = $state(false);
  $effect(() => {
    void src;
    failed = false;
  });
  let showImage = $derived(!!src && !failed);
</script>

<span
  class="tb-logo"
  class:img={showImage}
  aria-hidden="true"
  data-testid="logo"
  data-brand={mark.brand?.key ?? ""}
  style:width={`${size}px`}
  style:height={`${size}px`}
  style:font-size={`${Math.round(size * (mark.text.length > 2 ? 0.3 : mark.text.length > 1 ? 0.38 : 0.46))}px`}
  style:background={showImage ? "#fff" : mark.bg}
  style:color={mark.fg}
>
  {#if showImage}
    <img src={src} alt="" onerror={() => (failed = true)} />
  {:else}
    {mark.text}
  {/if}
</span>

<style>
  .tb-logo {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    border-radius: 50%;
    font-weight: 600;
    letter-spacing: 0.01em;
    line-height: 1;
    overflow: hidden;
    user-select: none;
    vertical-align: middle;
    /* A faint ring keeps a black or white circle visible on a dark or light page. */
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ink, #888) 14%, transparent);
  }
  img { width: 100%; height: 100%; object-fit: contain; }
</style>
