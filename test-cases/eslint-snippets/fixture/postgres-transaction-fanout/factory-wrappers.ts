import dbDefault, { connect, Pool, client as importedClient } from "@example/db";
import * as dbMod from "@example/db";
import otherDefault, { connect as otherConnect } from "@another/db";
import { connect as localConnect } from "./db";

declare const moduleName: string;
declare const methodKey: string;
declare const fallbackTx: (cb: (session: { query: (sql: string) => Promise<unknown> }) => Promise<unknown>) => Promise<unknown>;

// Positive: factory results and non-namespace receivers with configured-module provenance.
const db = connect();
db.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

connect().withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const awaitedDb = await connect();
awaitedDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const nsDb = dbMod.connect();
nsDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const pool = new Pool();
const client = await pool.connect();
client.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

dbDefault.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
dbDefault.connect().withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

importedClient.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const cjsDb = require("@example/db").connect();
cjsDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const dynamicDb = require(moduleName).connect();
dynamicDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const aliasDb = db;
aliasDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const { withTransaction: destructuredTx } = connect();
destructuredTx(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

// Counterexamples: unrelated same-named methods, non-configured methods, reassigned bindings, single-query batches.
const otherDb = otherConnect();
otherDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

otherDefault.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const localDb = localConnect();
localDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

function makeLocal() {
  return { withTransaction: (cb: (s: { query: (sql: string) => Promise<unknown> }) => Promise<unknown>) => cb({ query: async () => {} }) };
}
const localMade = makeLocal();
localMade.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const localObj = {
  withTransaction: (cb: (s: { query: (sql: string) => Promise<unknown> }) => Promise<unknown>) => cb({ query: async () => {} }),
};
localObj.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

export function runWithParam(runner: { withTransaction: typeof db.withTransaction }) {
  return runner.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
}

let mutableDb = connect();
mutableDb = otherDb;
mutableDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

db.otherMethod(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

db.withTransaction(({ query }) => Promise.all([query("SELECT 1"), 2]));

db[methodKey](({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const { withTransaction: defaultedTx = fallbackTx } = connect();
defaultedTx(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const { [methodKey]: computedTx } = connect();
computedTx(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const { withTransaction: otherDestructuredTx } = otherConnect();
otherDestructuredTx(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

function localRun(cb: (s: { query: (sql: string) => Promise<unknown> }) => Promise<unknown>) {
  return cb({ query: async () => {} });
}
localRun(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

let { withTransaction: letTx } = connect();
letTx = otherDestructuredTx;
letTx(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

connect()(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

const directFn = connect();
directFn(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

connect(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

export const standalone = ({ query }: { query: (sql: string) => Promise<unknown> }) =>
  Promise.all([query("SELECT 1"), query("SELECT 2")]);

declare const runners: Array<{ withTransaction: typeof db.withTransaction }>;
for (const { withTransaction: loopTx } of runners) {
  loopTx(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
}
