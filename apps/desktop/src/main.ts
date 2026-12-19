import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { goTo } from "./lib/goTo";
import { setGoHandler } from "./turtlebox/tb-go.js";
import { inTauri } from "./lib/api";
import { installGlobalHandlers, shellReporter } from "./lib/clientLog";
import { changed, DOMAINS } from "./lib/dataChanges.svelte";

// Empty-state and hint links (TbGoLink) go wherever Golden's goTo sends them.
setGoHandler(goTo);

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
