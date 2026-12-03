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

function localFactory() {
  return { chat: { completions: {} } };
}
const { client: { chat: { completions: fromFactory } } = new OpenAI() } = {
  client: localFactory(),
};
void fromFactory;

const nestedSource = { get wrapper() { return { client: { completions: {} } }; } };
const {
  wrapper: {
    completions: outer,
    client: { completions: inner } = new OpenAI().chat,
  } = new OpenAI().chat,
} = nestedSource;
void [outer, inner];

const {
  wrapper: {
    completions: absentOuter,
    client: { completions: absentInner } = new OpenAI().chat,
  } = new OpenAI().chat,
} = {};
void [absentOuter, absentInner];

export function computedLocal(key, value) {
  const { [key]: { chat: { completions: computed } } } = value;
  return computed;
}

export function factoryOptions(getOptions) {
  const {
    wrapper: { client: { completions: fromOptions } = new OpenAI().chat },
  } = { wrapper: getOptions() };
  return fromOptions;
}

export function conditionalWrapper(flag, production, development) {
  const { client: { chat: { completions: sdk } } } = flag
    ? { client: new OpenAI(production) }
    : { client: new OpenAI(development) };
  const { client: { chat: { completions: local } } = new OpenAI() } = flag
    ? { client: localClient }
    : { client: { chat: { completions: {} } } };
  return [sdk, local];
}

import mutable from "./module-client.mjs";

mutable.client = new OpenAI();
const { client: fromWrite } = mutable;
fromWrite.chat.completions.create({});

export function spreadSetters(values) {
  const { client: { completions: setterOnly } = new OpenAI().chat } = {
    ...values,
    set client(value) {},
  };
  const { client: { completions: maybeGetter } = new OpenAI().chat } = {
    get client() { return local; },
    ...values,
    set client(value) {},
  };
  return [setterOnly, maybeGetter];
}

export function nestedConditional(flag) {
  const { wrapper: { client: { chat: { completions: sdk } } } } = flag
    ? { wrapper: { client: new OpenAI() } }
    : { wrapper: { client: new OpenAI() } };
  const { wrapper: { client: { chat: { completions: local } } = new OpenAI() } } = flag
    ? { wrapper: { client: localClient } }
    : { wrapper: { client: { chat: { completions: {} } } } };
  const { wrapper: { client: { chat: { completions: fallback } } = new OpenAI() } } = flag
    ? { wrapper: { client: localClient } }
    : { wrapper: {} };
  return [sdk, local, fallback];
}

mutable.client.chat.completions.create({});
