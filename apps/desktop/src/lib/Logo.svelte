<script lang="ts">
  import { markFor, textOn } from "./logos";
  import { colorFromBank, companyImage, ensureLogos, imageFor, wantCompanyLogo } from "./logoImages.svelte";

  // A small round logo for an account, bill, subscription or merchant. The name is shown beside it,
  // so the circle is decorative. `src` is a logo image the person allowed; without it, a logo their bank
  // connection provided, or one downloaded with Company logos on (see logoImages), is used; without one, or if it fails to load, the circle shows
  // the company's initial in its brand colour, or a colour picked from the name.
  let { name, src = null, size = 28 }: { name: string | null | undefined; src?: string | null; size?: number } = $props();
  ensureLogos();
  let mark = $derived(markFor(name));
  let image = $derived(src ?? imageFor(name) ?? companyImage(mark.brand?.key));
  $effect(() => {
    if (!image && mark.brand) wantCompanyLogo(mark.brand.key);
  });
  // A bank connection's own colour beats the colour picked from the name, but not a known brand's.
  let bankColor = $derived(mark.brand ? null : colorFromBank(name));
  let bg = $derived(bankColor ?? mark.bg);
  let fg = $derived(bankColor ? textOn(bankColor) : mark.fg);
  let failed = $state(false);
  $effect(() => {
    void image;
    failed = false;
  });
  let showImage = $derived(!!image && !failed);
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
  style:background={showImage ? "#fff" : bg}
  style:color={fg}
>
  {#if showImage}
    <img src={image} alt="" onerror={() => (failed = true)} />
  {:else if mark.icon}
    <svg viewBox="0 0 24 24" width={Math.round(size * 0.56)} height={Math.round(size * 0.56)} fill="currentColor" focusable="false"><path d={mark.icon} /></svg>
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
