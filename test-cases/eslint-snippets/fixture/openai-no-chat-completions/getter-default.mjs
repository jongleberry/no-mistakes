import OpenAI from "openai";

const local = { completions: { create() {} } };
const source = { get client() { return local; } };
const { client: { completions } = new OpenAI().chat } = source;
completions.create();

const { client: { completions: missing } = new OpenAI().chat } = {};
missing.create();
