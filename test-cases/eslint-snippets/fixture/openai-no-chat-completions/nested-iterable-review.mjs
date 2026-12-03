import OpenAI from "openai";
import importedRows from "./rows.js";
import importedRow from "./row.js";
import untouchedRows from "./untouched.js";

importedRows[0] = new OpenAI();
for (const { chat: { completions } } of importedRows) {}
importedRow[0] = new OpenAI();
for (const [{ chat: { completions } }] of [importedRow]) {}
for (const { chat: { completions } } of untouchedRows) {}

const local = { chat: { completions: { create() {} } } };
const holder = { client: local, sort() {} };
holder.sort();
holder.client.chat.completions.create();

const rows = [[[local, new OpenAI()]]];
const method = flag ? "reverse" : "slice";
rows[0][0][method]();
rows[0][0][0].chat.completions.create();
for (const [[{ chat: { completions } }]] of rows) {}

for (const [[{ chat: { completions } }]] of [[class {
  static iterator = (this[Symbol.iterator] = function* () {
    yield new OpenAI();
  });
}]]) {}
for (const [[{ chat: { completions } }]] of [[class { static kind = "safe"; }]]) {}

const wrappedClients = [local];
({ value: wrappedClients[0] }).value = {};
wrappedClients[0].chat.completions.create();
const assignedClients = [local];
({ value: assignedClients[0] } = { value: new OpenAI() });
assignedClients[0].chat.completions.create();

const sparseRows = [,];
sparseRows[0] = [[new OpenAI()]];
for (const [[{ chat: { completions } }]] of sparseRows) {}
const untouchedSparseRows = [,];
for (const [[{ chat: { completions } }]] of untouchedSparseRows) {}

const sharedRow = [{}];
const holders = [sharedRow];
holders[0][0] = new OpenAI();
for (const [[{ chat: { completions } }]] of [[sharedRow]]) {}

const localRow = [local];
const localHolders = [localRow];
localHolders[0] = [new OpenAI()];
for (const [[{ chat: { completions } }]] of [[localRow]]) {}

const siblingRow = [local, {}];
const siblingHolders = [siblingRow];
siblingHolders[0][1] = {};
for (const [{ chat: { completions } }] of [siblingRow]) {}

const dynamicRows = [[new OpenAI(), local]];
dynamicRows[index].reverse();
dynamicRows[0][0].chat.completions.create();

const aliasRow = [{}];
const aliasHolders = [aliasRow];
const aliasOfHolder = aliasHolders;
aliasOfHolder[0][0] = new OpenAI();
for (const [[{ chat: { completions } }]] of [[aliasRow]]) {}

for (const [[{ chat: { completions } }]] of [[class {
  static {
    this[Symbol.iterator] = function* () {
      yield new OpenAI();
    };
  }
}]]) {}

const indexedClients = [{}, local];
const indexedHolders = [indexedClients];
indexedHolders[0][0] = new OpenAI();
indexedClients[0].chat.completions.create();
indexedClients[1].chat.completions.create();

const metadataRow = { chat: { completions: {} } };
metadataRow.chat.label = "local";
for (const [{ chat: { completions } }] of [[metadataRow]]) {}

const changedRow = { chat: { completions: {} } };
changedRow.chat.completions = new OpenAI();
for (const [{ chat: { completions } }] of [[changedRow]]) {}

for (const [{ client: { chat: { completions } } }] of [[{ client: flag ? new OpenAI() : local }]]) {}
for (const [{ client: { chat: { completions } } }] of [[{ client: flag ? new OpenAI() : new OpenAI() }]]) {}
for (const [{ client: { chat: { completions } } }] of [[{ client: flag ? local : local }]]) {}
for (const [{ chat: { completions } }] of [[flag ? { chat: new OpenAI().chat } : { chat: local.chat }]]) {}
for (const [{ chat: { completions } }] of [[flag ? { chat: new OpenAI().chat } : { chat: new OpenAI().chat }]]) {}
for (const [{ chat: { completions } }] of [[flag ? { chat: local.chat } : { chat: local.chat }]]) {}
const conditionalRow = flag ? { chat: new OpenAI().chat } : { chat: local.chat };
for (const [{ chat: { completions } }] of [[conditionalRow]]) {}

const selectedArrayRow = { clients: [local], siblings: [] };
selectedArrayRow.clients.unshift(new OpenAI());
for (const [{ clients: [{ chat: { completions } }] }] of [[selectedArrayRow]]) {}
const siblingArrayRow = { clients: [local], siblings: [] };
siblingArrayRow.siblings.unshift(new OpenAI());
for (const [{ clients: [{ chat: { completions } }] }] of [[siblingArrayRow]]) {}

for (const [{ chat: { completions } } = new OpenAI()] of ["", [local]]) {}

for (const [{ chat: { completions } = {} }] of [[flag ? { chat: new OpenAI().chat } : {}]]) {}
for (const [{ chat: { completions } = {} }] of [[flag ? { chat: new OpenAI().chat } : { get chat() {} }]]) {}
for (const [{ chat: { completions } = new OpenAI().chat }] of [[flag ? {} : {}]]) {}
for (const [{ chat: { completions } = {} }] of [[flag ? {} : { chat: new OpenAI().chat }]]) {}
for (const [{ chat: { completions } = {} }] of [[flag ? { chat: local.chat } : {}]]) {}

const prefixRows = [[{ service: local.chat }]];
prefixRows[0][0].service = new OpenAI().chat;
for (const [{ service: { completions } }] of prefixRows) {}
const replacedPrefixRows = [[{ service: new OpenAI().chat }]];
replacedPrefixRows[0][0].service = local.chat;
for (const [{ service: { completions } }] of replacedPrefixRows) {}
const siblingPrefixRows = [[{ service: local.chat }]];
siblingPrefixRows[0][0].label = "safe";
for (const [{ service: { completions } }] of siblingPrefixRows) {}

for (const [{ wrapper: { client: { chat: { completions } } } }] of [[flag ? { wrapper: { client: new OpenAI() } } : { wrapper: { client: new OpenAI() } }]]) {}
for (const [{ wrapper: { client: { chat: { completions } } } }] of [[flag ? { wrapper: { client: new OpenAI() } } : { wrapper: { client: local } }]]) {}
for (const [{ wrapper: { client: { chat: { completions } } } }] of [[flag ? { wrapper: { client: local } } : { wrapper: { client: local } }]]) {}
for (const [{ wrapper: { client: { chat: { completions } } } = {} }] of [[flag ? { wrapper: { client: new OpenAI() } } : {}]]) {}
for (const [{ wrapper: { client: { chat: { completions } } } = {} }] of [[flag ? { wrapper: { client: new OpenAI() } } : { get wrapper() {} }]]) {}

import * as externalNamespaceRows from "./external-namespace-rows.mjs";
for (const { chat: { completions } } of externalNamespaceRows.load().items) {
  void completions;
}
externalNamespaceRows.current[0] = new OpenAI();
for (const { chat: { completions } } of externalNamespaceRows.current) {
  void completions;
}

function withRestRows(...[{ chat: { completions } }]) {
  void completions;
}
void withRestRows;
