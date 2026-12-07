import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import Assistants from "./Assistants.svelte";
import type { AssistantsPage } from "./api";

afterEach(cleanup);

const exe = "/Applications/Golden.app/Contents/MacOS/Golden";
const base: AssistantsPage = {
  access: { enabled: false, log: [], suggest: false, proposals: [] },
  setup: {
    command: exe,
    args: ["--mcp"],
    configJson: `{\n  "mcpServers": {\n    "golden": {\n      "command": "${exe}",\n      "args": ["--mcp"]\n    }\n  }\n}`,
    claudeConfigPath: "/Users/h/Library/Application Support/Claude/claude_desktop_config.json",
    claudeHasGolden: false,
    warning: null,
  },
};

function fake(over: Partial<AssistantsPage> = {}, errors: Record<string, Error> = {}) {
  const calls: { cmd: string; args?: Record<string, unknown> }[] = [];
  let p: AssistantsPage = { ...base, ...over };
  const invoke = async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (errors[cmd]) throw errors[cmd];
    if (cmd === "assistants_page") return p;
    if (cmd === "set_assistant_access") return (p = { ...p, access: { ...p.access, enabled: args?.on as boolean } });
    if (cmd === "clear_assistant_log") return (p = { ...p, access: { ...p.access, log: [] } });
    if (cmd === "add_to_claude_desktop") return (p = { ...p, setup: { ...p.setup, claudeHasGolden: true } });
    return null;
  };
  return { invoke, calls };
}

describe("Assistants settings", () => {
  it("starts off, shows the command and the config to paste", async () => {
    const { invoke } = fake();
    render(Assistants, { invoke });
    const toggle = (await screen.findByTestId("assist-toggle")) as HTMLInputElement;
    expect(toggle.checked).toBe(false);
    expect(screen.getByTestId("assist-command").textContent).toBe(`${exe} --mcp`);
    expect(screen.getByTestId("assist-json").textContent).toContain('"golden"');
    expect(screen.queryByTestId("assist-private")).toBeNull();
    expect(screen.getByTestId("assist-log-empty")).toBeTruthy();
  });

  it("turning access on says Private mode ends", async () => {
    const { invoke, calls } = fake();
    render(Assistants, { invoke });
    await fireEvent.click(await screen.findByTestId("assist-toggle"));
    expect(await screen.findByTestId("assist-private")).toBeTruthy();
    expect(calls.find((c) => c.cmd === "set_assistant_access")?.args).toEqual({ on: true });
  });

  it("adds Golden to Claude Desktop and then says it's set up", async () => {
    const { invoke, calls } = fake();
    render(Assistants, { invoke });
    await fireEvent.click(await screen.findByTestId("assist-add"));
    expect(await screen.findByTestId("assist-claude-ok")).toBeTruthy();
    expect(screen.getByTestId("assist-note").textContent).toContain("reopen Claude Desktop");
    expect(calls.some((c) => c.cmd === "add_to_claude_desktop")).toBe(true);
  });

  it("shows a refusal to touch a broken Claude file", async () => {
    const { invoke } = fake({}, { add_to_claude_desktop: new Error("isn't valid JSON, so Golden left it alone") });
    render(Assistants, { invoke });
    await fireEvent.click(await screen.findByTestId("assist-add"));
    expect((await screen.findByTestId("assist-error")).textContent).toContain("left it alone");
  });

  it("lists what assistants read and can clear it", async () => {
    const { invoke } = fake({ access: { enabled: true, suggest: false, proposals: [], log: [{ at: 1_765_000_000, tool: "cash_flow", ok: true }, { at: 1_765_000_100, tool: "forecast", ok: false }] } });
    render(Assistants, { invoke });
    const log = await screen.findByTestId("assist-log");
    expect(log.textContent).toContain("cash flow");
    expect(log.textContent).toContain("forecast (didn't work)");
    await fireEvent.click(screen.getByTestId("assist-clear"));
    expect(await screen.findByTestId("assist-log-empty")).toBeTruthy();
  });

  it("warns when Golden runs from the disk image", async () => {
    const { invoke } = fake({ setup: { ...base.setup, warning: "Move Golden to your Applications folder" } });
    render(Assistants, { invoke });
    expect((await screen.findByTestId("assist-warning")).textContent).toContain("Applications");
  });
});

describe("Assistant suggestions", () => {
  const pend = (id: string, summary: string) => ({ id, at: 1_765_000_000, change: { kind: "budget" }, summary, reason: "You overspend here.", status: "pending" as const, result: null });

  it("lists waiting suggestions with the assistant's reason and approves one", async () => {
    const { invoke, calls } = fake({ access: { enabled: true, log: [], suggest: true, proposals: [pend("a", "Monthly budget of $300.00 for Dining")] } });
    const approveInvoke = async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "decide_suggestion") {
        calls.push({ cmd, args });
        return { ...base, access: { enabled: true, log: [], suggest: true, proposals: [{ ...pend("a", "Monthly budget of $300.00 for Dining"), status: "approved", result: "Budget saved." }] } };
      }
      return invoke(cmd, args);
    };
    render(Assistants, { invoke: approveInvoke });
    const list = await screen.findByTestId("assist-pending");
    expect(list.textContent).toContain("Dining");
    expect(list.textContent).toContain("The assistant says: You overspend here.");
    await fireEvent.click(screen.getByTestId("assist-approve"));
    expect((await screen.findByTestId("assist-decided")).textContent).toContain("Approved");
    expect(calls.find((c) => c.cmd === "decide_suggestion")?.args).toEqual({ id: "a", approve: true });
  });

  it("shows why an approval couldn't be made", async () => {
    let p: AssistantsPage = { ...base, access: { enabled: true, log: [], suggest: true, proposals: [pend("a", "File X under Dining")] } };
    const invoke = async (cmd: string) => {
      if (cmd === "assistants_page") return p;
      if (cmd === "decide_suggestion") {
        p = { ...p, access: { ...p.access, proposals: [{ ...p.access.proposals[0], status: "failed", result: "Your 14-day trial has ended." }] } };
        throw new Error("Your 14-day trial has ended.");
      }
      return null;
    };
    render(Assistants, { invoke });
    await fireEvent.click(await screen.findByTestId("assist-approve"));
    expect((await screen.findByTestId("assist-error")).textContent).toContain("trial");
    expect((await screen.findByTestId("assist-decided")).textContent).toContain("Couldn't be made");
  });

  it("hides suggestions while read access is off and turns suggesting on", async () => {
    const off = fake();
    render(Assistants, { invoke: off.invoke });
    await screen.findByTestId("assist-toggle");
    expect(screen.queryByTestId("assist-suggest")).toBeNull();
    cleanup();
    const on = fake({ access: { enabled: true, log: [], suggest: false, proposals: [] } });
    const inv = async (cmd: string, args?: Record<string, unknown>) =>
      cmd === "set_assistant_suggestions" ? { ...base, access: { enabled: true, log: [], suggest: true, proposals: [] } } : on.invoke(cmd, args);
    render(Assistants, { invoke: inv });
    await fireEvent.click(await screen.findByTestId("assist-suggest"));
    expect(await screen.findByTestId("assist-none-pending")).toBeTruthy();
  });
});
