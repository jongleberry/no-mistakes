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
const indexed = { 1: true, 1n: false, client: new OpenAI() };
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

const assigned = { client: {} };
assigned.client = new OpenAI();
assigned.client.chat.completions.create({});

const untouched = { client: new OpenAI() };
untouched.other = 1;
untouched.client.chat.completions.create({});

const paren = { client: {} };
(paren).client = new OpenAI();
paren.client.chat.completions.create({});

const literalWrite = { client: new OpenAI() };
literalWrite["client"] = {};
literalWrite.client.chat.completions.create({});

const otherKey = "other";
const kept = { client: new OpenAI() };
kept[otherKey] = 1;
kept.client.chat.completions.create({});

let opaque;
const opaqueWrite = { client: new OpenAI() };
opaqueWrite[opaque] = 1;
opaqueWrite.client.chat.completions.create({});

const viaGetter = {
  get client() {
    return new OpenAI();
  },
};
viaGetter.client.chat.completions.create({});

const viaMethod = {
  client() {
    return new OpenAI();
  },
};
viaMethod.client.chat.completions.create({});

function hide(extra) {
  const holder = { client: {}, ...extra };
  holder.client.chat.completions.create({});
}

let index;
const nestedWrite = { client: new OpenAI() };
nestedWrite[index].chat = 1;
nestedWrite.client.chat.completions.create({});

const both = { client: new OpenAI() };
void both[dynamicName.name];
both.client.chat.completions.create({});

({ client: new OpenAI() }).client.chat.completions.create({});

const count = 1;
const countAlias = count.chat;
countAlias.completions.create({});

const rebound = { client: {} };
({ client: rebound.client } = { client: new OpenAI() });
rebound.client.chat.completions.create({});

const slots = { client: {} };
[slots.client] = [new OpenAI()];
slots.client.chat.completions.create({});

const keyed = { client: new OpenAI() };
let renamed;
({ [keyed.client]: renamed } = { [keyed.client]: 1 });
keyed.client.chat.completions.create({});

const overwritten = { client: {} };
({ client: overwritten.client = new OpenAI() } = {});
overwritten.client.chat.completions.create({});

const source = { client: new OpenAI() };
const target = {};
({ client: target.renamed = source.client } = {});
source.client.chat.completions.create({});

const restBox = { client: {} };
({ ...restBox.client } = { client: new OpenAI() });
restBox.client.chat.completions.create({});

const looped = { client: {} };
for ({ client: looped.client } of [{ client: new OpenAI() }]) {
  looped.client.chat.completions.create({});
}

const iterated = { client: new OpenAI() };
for (const item of iterated.client) {
  void item;
}
iterated.client.chat.completions.create({});

const viaAccessor = {
  get client() {
    return new OpenAI();
  },
  set client(value) {},
};
viaAccessor.client.chat.completions.create({});

const viaSetter = {
  set client(value) {},
};
viaSetter.client.chat.completions.create({});

const spreadCall = {
  client: {},
  ...(() => ({ client: new OpenAI() }))(),
};
spreadCall.client.chat.completions.create({});

function hiddenClient() {
  return { client: new OpenAI() };
}
const hiddenSpread = { client: {}, ...hiddenClient() };
hiddenSpread.client.chat.completions.create({});

let flag = true;
const conditionalSpread = {
  client: {},
  ...(flag ? { client: new OpenAI() } : {}),
};
conditionalSpread.client.chat.completions.create({});

const one = 1;
const primitiveSpread = { client: new OpenAI(), ...one };
primitiveSpread.client.chat.completions.create({});

const inlinePrimitive = { client: new OpenAI(), ...1 };
inlinePrimitive.client.chat.completions.create({});

const nothing = null;
const nullSpread = { client: new OpenAI(), ...nothing };
nullSpread.client.chat.completions.create({});

const pattern = /a/;
const regexSpread = { client: new OpenAI(), ...pattern };
regexSpread.client.chat.completions.create({});

class SpreadClass {
  static client = new OpenAI();
}
const fromClass = { client: {}, ...SpreadClass };
fromClass.client.chat.completions.create({});

const fromFree = { client: new OpenAI(), ...notDeclared };
fromFree.client.chat.completions.create({});

const left = right;
const right = left;
const cyclicSpread = { client: new OpenAI(), ...left };
cyclicSpread.client.chat.completions.create({});

const fromGlobal = { client: {}, ...globalThis };
fromGlobal.client.chat.completions.create({});

function spreadArgs() {
  const fromArgs = { client: {}, ...arguments };
  fromArgs.client.chat.completions.create({});
}

const aliasedHolder = { client: {} };
const holderAlias = aliasedHolder;
holderAlias.client = new OpenAI();
holderAlias.client.chat.completions.create({});

const origWritten = { client: {} };
const origAlias = origWritten;
origWritten.client = new OpenAI();
origAlias.client.chat.completions.create({});

const cleanBase = { client: { chat: { completions: { create() {} } } } };
const cleanAlias = cleanBase;
cleanAlias.client.chat.completions.create({});

const protoSdk = { __proto__: { client: new OpenAI() } };
protoSdk.client.chat.completions.create({});

const protoOverridden = {
  client: { chat: { completions: { create() {} } } },
  __proto__: { client: new OpenAI() },
};
protoOverridden.client.chat.completions.create({});

const protoNull = { __proto__: null };
protoNull.client.chat.completions.create({});

function protoArg(proto) {
  const withProto = { __proto__: proto };
  withProto.client.chat.completions.create({});
}

const cyclicProto = { __proto__: cyclicProto };
cyclicProto.client.chat.completions.create({});

const computedProto = { ["__proto__"]: new OpenAI() };
computedProto["__proto__"].chat.completions.create({});

const aliasHolder = { client: {} };
const holderAliasWrite = aliasHolder;
holderAliasWrite.client = new OpenAI();
aliasHolder.client.chat.completions.create({});

let assignedAlias;
const assignHolder = { client: {} };
assignedAlias = assignHolder;
assignedAlias.client = new OpenAI();
assignHolder.client.chat.completions.create({});

const nestedHolder = {
  nested: { client: {} },
  other: { client: { chat: { completions: { create() {} } } } },
};
const nestedAlias = nestedHolder.nested;
nestedAlias.client = new OpenAI();
nestedHolder.nested.client.chat.completions.create({});
nestedHolder.other.client.chat.completions.create({});

const {
  nested: {
    client: { chat: { completions: destructuredNested } },
  },
} = nestedHolder;
destructuredNested.create({});

const cleanNested = { nested: { client: { chat: { completions: { create() {} } } } } };
const cleanNestedAlias = cleanNested.nested;
cleanNestedAlias.client.chat.completions.create({});

const setterOnly = { client: new OpenAI(), set client(value) {} };
setterOnly.client?.chat.completions.create({});

const getterAndSetter = {
  get client() { return new OpenAI(); },
  set client(value) {},
};
getterAndSetter.client?.chat.completions.create({});
