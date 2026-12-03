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
