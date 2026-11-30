import { write } from "@example/db";

declare const ids: string[];

async function runBatch(items: string[], update: (id: string) => unknown) {
  await Promise.all(items.map((id) => update(id)));
}

await runBatch(ids, (id) => write("UPDATE widgets SET ready = true WHERE id = $1", [id]));
await runBatch(ids, (id) => id.length);

const runDirect = async (items: string[], update: (id: string) => unknown) => {
  await Promise.all(items.map(update));
};

await runDirect(ids, write);
await runDirect(ids, (id) => id.length);

function mapUnrelated(items: string[], update: (id: string) => unknown) {
  return Promise.all(items.map((update) => update.length));
}

await mapUnrelated(ids, write);

await runBatch(["bounded"], write);

declare const args: [string[], (id: string) => unknown];
await runBatch(...args);

declare const moduleName: string;
const { write: dynamicWrite } = require(moduleName);
await runBatch(ids, dynamicWrite);
await Promise.all(ids.map((id) => dynamicWrite(id)));

function runDefault(items: string[] = [], update: (id: string) => unknown) {
  return Promise.all(items.map(update));
}

await runDefault(["bounded"], write);
await runDefault(ids, write);

function runAliased(items: string[], update: (id: string) => unknown) {
  const rows = items;
  const selected = rows;
  return Promise.all(selected.map(update));
}

await runAliased(["bounded"], write);
await runAliased(ids, write);

function runWithThis(
  this: void,
  items: string[],
  update: (id: string) => unknown,
  ignored?: (id: string) => unknown,
) {
  return Promise.all(items.map(update));
}

await runWithThis(ids, (id) => id, write);
await runWithThis(["bounded"], write);
await runWithThis(ids, write);

function runMutable(items: string[], update: (id: string) => unknown) {
  let rows = items;
  rows = ids;
  return Promise.all(rows.map(update));
}

await runMutable(["bounded"], write);

function runLet(items: string[], update: (id: string) => unknown) {
  let rows = items;
  return Promise.all(rows.map(update));
}

await runLet(ids, write);

declare function loadMore(items: string[]): string[];
function runFactory(items: string[], update: (id: string) => unknown) {
  const rows = loadMore(items);
  return Promise.all(rows.map(update));
}

await runFactory(["bounded"], write);

await runBatch(ids, (id) => () => write("SELECT $1", [id]));
await runBatch(ids, (id) => (() => write("SELECT $1", [id]))());

await runBatch?.(ids, write);
await runBatch?.(["bounded"], write);
await runBatch(...[ids, write]);
await runBatch(...[["bounded"], write]);

let runReplaceable = (items: string[], update: (id: string) => unknown) => {
  return Promise.all(items.map(update));
};
await runReplaceable(ids, write);

declare function load(id: string): Promise<string>;
declare function withTx(task: () => Promise<unknown>): Promise<unknown>;

await Promise.all(ids.map((id) => load(id).then((row) => write("SELECT $1", [row]))));
await runBatch(ids, (id) => load(id).then((row) => write("SELECT $1", [row])));
await runBatch(ids, (id) => withTx(async () => write("SELECT $1", [id])));
