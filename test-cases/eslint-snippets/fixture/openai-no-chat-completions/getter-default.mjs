import OpenAI from "openai";

const local = { completions: { create() {} } };
const source = { get client() { return local; } };
const { client: { completions } = new OpenAI().chat } = source;
completions.create();

const { client: { completions: missing } = new OpenAI().chat } = {};
missing.create();

const localClient = { chat: { completions: { create() {} } } };
const { client: { chat: { completions: definedLogical } } = new OpenAI() } = {
  client: localClient || {},
};
definedLogical.create();

const { client: { chat: { completions: absentLogical } } = new OpenAI() } = {
  client: void 0 || void 0,
};
absentLogical.create();
