<script lang="ts">
  import { fileScan, type FiledDoc, type Invoke } from "./api";

  type Media = Pick<MediaDevices, "getUserMedia" | "enumerateDevices">;
  let {
    invoke,
    media = typeof navigator !== "undefined" ? navigator.mediaDevices : undefined,
    grab,
    onfiled,
  }: {
    invoke?: Invoke;
    media?: Media;
    /** Takes the current frame as JPEG bytes (tests pass their own). */
    grab?: (video: HTMLVideoElement) => Promise<Uint8Array>;
    onfiled?: (d: FiledDoc[]) => void;
  } = $props();

  let open = $state(false);
  let cameras = $state<MediaDeviceInfo[]>([]);
  let cameraId = $state("");
  let pages = $state<{ bytes: Uint8Array; url: string }[]>([]);
  let error = $state("");
  let busy = $state(false);
  let video = $state<HTMLVideoElement | undefined>(undefined);
  let stream: MediaStream | null = null;

  function stop() {
    stream?.getTracks().forEach((t) => t.stop());
    stream = null;
  }

  async function start(id = cameraId) {
    error = "";
    stop();
    if (!media?.getUserMedia) {
      error = "No camera is available here. Use your scanner app, or save scans into the Inbox folder.";
      return;
    }
    try {
      stream = await media.getUserMedia({
        video: id ? { deviceId: { exact: id } } : { facingMode: "environment", width: { ideal: 2480 }, height: { ideal: 3508 } },
        audio: false,
      });
      if (video) {
        try {
          video.srcObject = stream;
          await video.play();
        } catch {
          // autoplay starts it anyway
        }
      }
      cameras = (await media.enumerateDevices()).filter((d) => d.kind === "videoinput");
    } catch (e) {
      error =
        e instanceof Error && e.name === "NotAllowedError"
          ? "Golden isn't allowed to use the camera. Allow it in your computer's privacy settings, then try again."
          : "The camera couldn't be started. Check that it's connected and not in use by another app.";
    }
  }

  async function show() {
    open = true;
    pages = [];
    await Promise.resolve();
    await start();
  }

  function close() {
    stop();
    pages.forEach((p) => URL.revokeObjectURL?.(p.url));
    pages = [];
    open = false;
  }

  async function defaultGrab(v: HTMLVideoElement): Promise<Uint8Array> {
    const c = document.createElement("canvas");
    c.width = v.videoWidth;
    c.height = v.videoHeight;
    c.getContext("2d")?.drawImage(v, 0, 0);
    const blob: Blob = await new Promise((res, rej) => c.toBlob((b) => (b ? res(b) : rej(new Error("No picture"))), "image/jpeg", 0.88));
    return new Uint8Array(await blob.arrayBuffer());
  }

  async function take() {
    error = "";
    try {
      const bytes = await (grab ?? defaultGrab)(video as HTMLVideoElement);
      const url = typeof URL.createObjectURL === "function" ? URL.createObjectURL(new Blob([bytes as BlobPart], { type: "image/jpeg" })) : "";
      pages = [...pages, { bytes, url }];
    } catch {
      error = "That page couldn't be taken. Try again.";
    }
  }

  function remove(i: number) {
    URL.revokeObjectURL?.(pages[i].url);
    pages = pages.filter((_, j) => j !== i);
  }

  const two = (n: number) => String(n).padStart(2, "0");
  function stamp(d = new Date()) {
    return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}${two(d.getMinutes())}`;
  }

  async function finish() {
    busy = true;
    error = "";
    try {
      const d = await fileScan(
        pages.map((p) => p.bytes),
        stamp(),
        invoke,
      );
      onfiled?.(d);
      close();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
    busy = false;
  }

  $effect(() => () => stop());
</script>

<button type="button" onclick={show} disabled={open}>Scan with camera</button>
{#if open}
  <div class="camera" role="dialog" aria-label="Scan with camera">
    <p class="hint">
      Hold each page flat in good light so it fills the frame, then take it. On a Mac you can pick your iPhone as the camera.
    </p>
    {#if cameras.length > 1}
      <label>Camera
        <select bind:value={cameraId} onchange={() => start(cameraId)} aria-label="Camera">
          {#each cameras as c, i (c.deviceId)}<option value={c.deviceId}>{c.label || `Camera ${i + 1}`}</option>{/each}
        </select>
      </label>
    {/if}
    <!-- svelte-ignore a11y_media_has_caption -->
    <video bind:this={video} autoplay playsinline muted></video>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    <div class="row">
      <button type="button" onclick={take} disabled={busy || !!error}>Take page {pages.length + 1}</button>
      <button type="button" onclick={finish} disabled={busy || pages.length === 0}>
        {busy ? "Filing…" : pages.length === 0 ? "Done" : `Done, file ${pages.length} ${pages.length === 1 ? "page" : "pages"}`}
      </button>
      <button type="button" onclick={close} disabled={busy}>Cancel</button>
    </div>
    {#if pages.length}
      <ol class="pages">
        {#each pages as p, i}
          <li data-testid="scan-page">
            {#if p.url}<img src={p.url} alt={`Page ${i + 1}`} />{:else}Page {i + 1}{/if}
            <button type="button" aria-label={`Remove page ${i + 1}`} onclick={() => remove(i)}>×</button>
          </li>
        {/each}
      </ol>
    {/if}
  </div>
{/if}

<style>
  .camera { border: 1px solid var(--line); border-radius: 8px; padding: 12px; margin: 8px 0; }
  video { width: 100%; max-height: 420px; background: #000; border-radius: 6px; }
  .row { display: flex; gap: 8px; margin: 8px 0; }
  .pages { display: flex; gap: 8px; list-style: none; padding: 0; flex-wrap: wrap; }
  .pages li { position: relative; }
  .pages img { height: 90px; border: 1px solid var(--line); }
  .hint { color: var(--muted); font-size: 13px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .err { color: var(--danger); }
</style>
