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
