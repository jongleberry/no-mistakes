import { read } from "@example/db";
import createApp, { settings, shared } from "@example/server";
import { titledApp } from "./services";

type Table = Record<string, (id: string) => unknown>;
type App = Table & { [option: string]: any };

const app: App = createApp();
app.locals.title = "Items";
app.locals.format = (id: string) => read(id);
const api: App = createApp.create();
api.defaults.headers.common["X-Client"] = "items";
Object.assign(api.defaults, { timeout: 100 });
const log: App = createApp.log();
log.level = process.env.LOG_LEVEL ?? "info";
log.depth = -1;
const aliased: App = createApp();
const { locals } = aliased;
locals.title = "Items";
const target = aliased;
target.locals.label = `Items ${aliased.name}`;
const passed: App = createApp();
configure(passed);
settings.locals.title = "Items";

const patched: App = createApp();
patched.item = (id: string) => read(id);
const patchedKey: App = createApp();
patchedKey[process.argv[2]] = read;
const assigned: App = createApp();
Object.assign(assigned, { item: read });
const patchedAlias: App = createApp();
const alias = patchedAlias;
alias.item = read;
const patchedLater: App = createApp();
patch(patchedLater);
const both: App = createApp();
both.mode = "items";
both.mode = read;
const patchedLog: App = createApp.log();
patchedLog.level = "debug";
patchedLog.level = (id: string) => read(id);
const replacedLocals: App = createApp();
replacedLocals.locals = { item: read };
const assignedLocals: App = createApp();
Object.assign(assignedLocals.locals, { item: read });
shared.item = read;

export function setUpObjects(ids: string[], kind: string) {
  for (const id of ids) {
    app[kind](id);
    api[kind](id);
    log[kind](id);
    aliased[kind](id);
    aliased.locals[kind](id);
    passed[kind](id);
    settings[kind](id);
    titledApp[kind](id);
  }
}

export function replacedMembers(ids: string[], kind: string) {
  for (const id of ids) {
    patched[kind](id); // reported
    patchedKey[kind](id); // reported
    assigned[kind](id); // reported
    patchedAlias[kind](id); // reported
    patchedLater[kind](id); // reported
    both[kind](id); // reported
    patchedLog[kind](id); // reported
    app.locals[kind](id); // reported
    replacedLocals.locals[kind](id); // reported
    assignedLocals.locals[kind](id); // reported
    shared[kind](id); // reported
  }
}

function configure(given: App) {
  given.locals.title = "Items";
}

function patch(given: App) {
  given.item = (id: string) => read(id);
}

function recordEntry(entry: { level: string }, level: string) {
  entry.level = level;
}
