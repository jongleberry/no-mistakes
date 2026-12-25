import { read } from "@example/db";
import * as kit from "@example/kit";
import createApp, { Router, connect, wrap } from "@example/server";
import missing from "./missing";
import { appRoutes, childLog, sharedApp } from "./services";
import * as services from "./services";
import { label } from "./store";

type Load = (id: string) => unknown;
type Table = Record<string, Load>;
type App = Table & { use(plugin: unknown): void };

const app: App = createApp();
const options = { name: "items", port: 80, format: label };
const configured: Table = createApp(options);
const router = new Router({ strict: true }) as Table;
const child: Table = createApp.router({ deep: { on: true } }).child();
const stages: Record<string, Table> = { app, made: new Router() };
const hooked: Table = wrap({ item: (id: string) => id.trim() });

const chained: Table = createApp().get("/items", (id: string) => read(id));

const own: Table = makeTable();
const ownClass = new Handlers() as Table;
const named: Table = kit.createTools();
const given: Table = wrap({ item: (id: string) => read(id) });
const givenName: Table = wrap(own, [read]);
const givenNested: Table = new Router(wrap(Object.freeze({ item: read })));
const patchedApp: Table = createApp();
patchedApp.item = (id) => read(id);
let replaced: Table = createApp();
replaced = { item: (id) => read(id) };
const mixed: Record<string, Table> = { app, own: { item: (id) => read(id) } };

app.use(label);
setUp(app);

export async function packageObjects(ids: string[], kind: string) {
  const connection: Table = await connect();
  for (const id of ids) {
    app[kind](id);
    configured[kind](id);
    router[kind](id);
    child[kind](id);
    connection[kind](id);
    stages.app[kind](id);
    stages[kind][kind](id);
    hooked[kind](id);
    chained[kind](id);
    childLog[kind](id);
    services.childLog[kind](id);
    createApp()[kind](id);
  }
}

export function ownFunctions(ids: string[], kind: string, parameter: App) {
  for (const id of ids) {
    own[kind](id); // reported
    ownClass[kind](id); // reported
    named[kind](id); // reported
    given[kind](id); // reported
    givenName[kind](id); // reported
    givenNested[kind](id); // reported
    patchedApp[kind](id); // reported
    replaced[kind](id); // reported
    mixed[kind][kind](id); // reported
    sharedApp[kind](id); // reported
    appRoutes[kind](id); // reported
    parameter[kind](id); // reported
    missing[kind](id); // reported
  }
}

function makeTable(): Table {
  return { item: (id) => read(id) };
}

function setUp(target: App) {
  target.use(label);
}

declare class Handlers {}
