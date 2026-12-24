import { afterEach, beforeEach, expect, test } from "vitest";
import { buildApp, buildRows, defaults, seed } from "./support";

const baseRows = [{ id: 1 }];

let app: Awaited<ReturnType<typeof buildApp>>;
let account: { name: string };
let calls = 0;
let copied: { id: number }[] = [];
let draft: { title: string } | undefined;
let first: { id: number; tags: string[] };
let form: { count: number; fields: string[] };
let handlers: Record<string, () => void>;
let label = `none`;
let merged: { count: number };
let rows: { id: number; tags: string[] }[];
let session: { user: string };
let settings: { theme: string };
let status = "idle";
let user: { name: string };
let visits = 0;

beforeEach(async (context) => {
  app = await buildApp();
  ({ account } = await seed());
  copied = baseRows.slice();
  draft = undefined;
  const created = buildRows();
  first = created[0];
  form = { ...defaults, fields: [] };
  handlers = { save: () => {} };
  label = `run ${context.task.name}`;
  merged = Object.assign({}, defaults);
  rows = [{ id: 1, tags: [] }];
  const { user: seeded } = await seed();
  user = seeded;
  settings = context.task.retry ? { theme: "dark" } : { theme: "light" };
  calls = visits = 0;
  try {
    session = await app.login();
  } finally {
    status = "idle";
  }
});

let server: { port: number; close(): Promise<void> } | undefined;

afterEach(async () => {
  await server?.close();
  server = undefined;
});

test("changes values made by the hook, or values the rule cannot read", () => {
  app.add("route"); // report
  account.name = "Ada";
  copied.push({ id: 2 }); // report
  first.tags.push("new"); // report
  form.count += 1; // report
  form.fields.push("name"); // report
  handlers.save = () => {};
  merged.count = 2; // report
  rows[0].tags.push("new");
  user.name = "Ada"; // report
  settings.theme = "blue";
  session.user = "Ada"; // report
  expect(rows).toHaveLength(1);
});

test("assigns variables that the hook assigns", () => {
  draft = { title: "one" };
  draft.title = "two";
  calls++;
  visits += 1;
  label = "changed";
  status = "busy";
  expect(calls).toBe(1);
});

test("starts a server", async () => {
  server = await app.listen();
  expect(server.port).toBeGreaterThan(0);
});
