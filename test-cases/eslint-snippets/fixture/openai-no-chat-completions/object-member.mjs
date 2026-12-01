import OpenAI from "openai";

const holder = { client: new OpenAI() };
holder.client.chat.completions.create({});
const alias = holder.client;
alias.chat.completions.create({});
holder.missing.chat.completions.create({});

const key = "client";
const computed = { [key]: new OpenAI() };
computed.client.chat.completions.create({});
const named = { ["client"]: new OpenAI() };
named.client.chat.completions.create({});

const client = new OpenAI();
const spreadSdk = { ...client };
spreadSdk.chat.completions.create({});

const local = { chat: { completions: { create() {} } } };
const box = { api: local };
box.api.chat.completions.create({});
const copied = { ...local };
copied.chat.completions.create({});

const quoted = { "client": new OpenAI() };
quoted.client.chat.completions.create({});
const indexed = { 1: true, client: new OpenAI() };
indexed.client.chat.completions.create({});

function through(box) {
  const holder = { client: box };
  holder.client.chat.completions.create({});
  const alias = holder.client;
  alias.chat.completions.create({});
}

const cycle = { wrap: cycle };
cycle.wrap.chat.completions.create({});
const mirrored = { ...mirrored, client: new OpenAI() };
mirrored.client.chat.completions.create({});

let empty;
const filled = { ...empty, client: new OpenAI() };
filled.client.chat.completions.create({});

const hiddenKey = "secret";
const inner = { [hiddenKey]: new OpenAI() };
const wrapped = { ...inner };
wrapped.chat.completions.create({});

const plain = { other: true };
const replaced = { ...plain, client: new OpenAI() };
replaced.client.chat.completions.create({});

function localFactory() {}
const mixed = { ...localFactory, client: new OpenAI() };
mixed.client.chat.completions.create({});

const scalar = { client: 1 };
scalar.client.chat.completions.create({});
const scalarAlias = scalar.client;
scalarAlias.chat.completions.create({});

const dynamicName = { name: "client" };
const record = { client: new OpenAI() };
record[dynamicName.name].chat.completions.create({});
