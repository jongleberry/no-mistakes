import OpenAI from "openai";

const local = { chat: { completions: {} } };
const row = { labels: ["old"], chat: local.chat };
row.labels = ["new"];
for (const [{ labels: [label], chat: { completions } }] of [[row]]) {}

const siblings = { first: new OpenAI(), second: new OpenAI() };
siblings.first = local;
for (const [{ first: { chat: { completions: a } }, second: { chat: { completions: b } } }] of [[siblings]]) {}

const iterable = { *[Symbol.iterator]() { yield new OpenAI(); } };
for (const [{ items: [{ chat: { completions } }] }] of [[{ items: iterable }]]) {}
for (const [{ items: [{ chat: { completions } }] }] of [[{ items: [local] }]]) {}

const nested = { wrapper: { first: new OpenAI(), second: new OpenAI() } };
nested.wrapper.first = local;
for (const [{ wrapper: { first: { chat: { completions: a } }, second: { chat: { completions: b } } } }] of [[nested]]) {}

for (const [{ chat: { completions: { create, list } } }] of [[new OpenAI()]]) {}

for (const [[ignored], [{ chat: { completions } }]] of (flag ? [[[{}], [new OpenAI()]]] : [[[{}], [{}]]])) {}
for (const [[ignored], [{ chat: { completions } }]] of (flag ? [[[{}], [{}]]] : [[[{}], [{}]]])) {}
