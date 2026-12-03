import OpenAI from "openai";

const source = {};
const local = { chat: { completions: {} } };
for (const [[ignored], [{ chat: { completions } }]] of [[[], [flag ? { ...source } : { ...source, label: "" }]]]) {}
for (const [[{ chat: { completions } } = new OpenAI()]] of (flag ? [[[local]]] : [[[local]]])) {}
for (const [[{ chat: { completions } } = new OpenAI()]] of (flag ? [[[local]]] : [[[]]])) {}
for (const [[{ chat: { completions } } = new OpenAI()]] of (flag ? [[[]]] : [[[]]])) {}
for (const [[{ chat: { completions } } = new OpenAI()]] of [[[]]]) {}
for (const [[{ chat: { completions } } = new OpenAI()]] of [[[local]]]) {}
for (const [[ignored], [{ chat: { completions } }]] of [[[], [flag ? {} : {}]]]) {}
