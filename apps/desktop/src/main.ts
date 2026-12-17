import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { inTauri } from "./lib/api";
import { installGlobalHandlers, shellReporter } from "./lib/clientLog";
import { changed, DOMAINS } from "./lib/dataChanges.svelte";

if (inTauri()) {
  import("@tauri-apps/api/core").then((mod) => {
    installGlobalHandlers(window, shellReporter(mod.invoke as never));
  });
  // Changes the shell makes on its own (household sync with a partner) refresh the open screens too.
  import("@tauri-apps/api/event").then(({ listen }) =>
    listen<{ domains?: string[] }>("golden:data-changed", (e) => changed(e.payload?.domains ?? [...DOMAINS])),
  );
}

mount(App, { target: document.getElementById("app")! });
