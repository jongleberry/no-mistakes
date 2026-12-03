import OpenAI from "openai";

const [
  {
    chat: { completions },
  },
] = [new OpenAI()];
completions.create({});

const [
  {
    chat: { completions: local },
  },
] = [{ chat: { completions: { create() {} } } }];
local.create();

function use({
  clients: [{ chat: { completions: nested } }],
}) {
  return nested.create({});
}

const [kept, , ...rest] = [new OpenAI()];
void kept;
void rest;

const [...[{ chat: { completions: fromRest } }]] = [new OpenAI()];
fromRest.create({});

const [...{ chat: { completions: fromObjectRest } }] = [new OpenAI()];
void fromObjectRest;

const { clients: [{ chat: { completions: fromClients } }] } = { clients: [new OpenAI()] };
fromClients.create({});

const { clients: [{ chat: { completions: fromLocalClients } }] } = {
  clients: [{ chat: { completions: { create() {} } } }],
};
void fromLocalClients;

const { client: [{ chat: { completions: fromKnown } }] } = { client: new OpenAI() };
void fromKnown;

const { rows: [[{ chat: { completions: innerRow } }]] } = { rows: [new OpenAI()] };
void innerRow;

const { client: [{ chat: { completions: fromLocal } }] } = {
  client: { chat: { completions: { create() {} } } },
};
void fromLocal;

function listed() {
  return [new OpenAI()];
}
const [{ chat: { completions: awaited } }] = await listed();
awaited.create({});

function plainRows() {
  return [{ chat: { completions: { create() {} } } }];
}
const [{ chat: { completions: plainAwaited } }] = await plainRows();
plainAwaited.create({});

const [{ chat: { completions: missingFactory } }] = await notListed();
missingFactory.create({});

const [{ chat: { completions: nullishSdk } }] = null ?? [new OpenAI()];
nullishSdk.create({});

const [{ chat: { completions: eitherSdk } }] = [new OpenAI()] || [new OpenAI()];
eitherSdk.create({});

const [{ chat: { completions: nullishLocal } }] = null ?? [{ chat: { completions: { create() {} } } }];
nullishLocal.create({});

const box = { clients: [new OpenAI()] };
const [{ chat: { completions: boxMember } }] = box.clients;
boxMember.create({});

const boxAlias = box.clients;
const [{ chat: { completions: boxAliasEl } }] = boxAlias;
boxAliasEl.create({});

const localBox = { clients: [{ chat: { completions: { create() {} } } }] };
const [{ chat: { completions: localBoxEl } }] = localBox.clients;
localBoxEl.create({});

class StaticList {
  static clients = [new OpenAI()];
}
const [{ chat: { completions: staticListEl } }] = StaticList.clients;
staticListEl.create({});

const [{ chat: { completions: unknownBoxEl } }] = unknownBox.clients;
unknownBoxEl.create({});

const numBox = { missing: 1 };
const [{ chat: { completions: numBoxEl } }] = numBox.missing.x;
numBoxEl.create({});

const localElement = { chat: { completions: { create() {} } } };
const [
  {
    chat: { completions: fromFirstLocal },
  },
] = [localElement, new OpenAI()];
fromFirstLocal.create({});

const cleared = [localElement];
cleared[0] = undefined;
const [
  {
    chat: { completions: clearedDefault },
  } = new OpenAI(),
] = cleared;
clearedDefault.create({});

const alias1 = localElement;
const alias2 = alias1;
const alias3 = alias2;
const alias4 = alias3;
const alias5 = alias4;
const alias6 = alias5;
const alias7 = alias6;
const alias8 = alias7;
const [{ client: { chat: { completions: cappedDefault } } = new OpenAI() }] = [
  { client: alias8 },
];
cappedDefault.create({});

const [{ client: { chat: { completions: appliedDefault } } = new OpenAI() }] = [{}];
appliedDefault.create({});

function spreadDefault(overrides) {
  const [{ client: { chat: { completions: fallback } } = new OpenAI() }] = [{ ...overrides }];
  fallback.create({});
}

const [, ...[{ chat: { completions: restDefault } } = new OpenAI()]] = [null, localElement];
restDefault.create({});

const [, ...[{ chat: { completions: emptyRestDefault } } = new OpenAI()]] = [localElement];
emptyRestDefault.create({});

function conditionalDefault(flag, runtime) {
  const [{ client: { chat: { completions: bothDefined } } = new OpenAI() }] = [
    { client: flag ? localElement : {} },
  ];
  const [{ client: { chat: { completions: bothAbsent } } = new OpenAI() }] = [
    { client: flag ? void 0 : void 0 },
  ];
  const [{ client: { chat: { completions: maybeDefined } } = new OpenAI() }] = [
    { client: flag ? localElement : runtime },
  ];
  void [bothDefined, bothAbsent, maybeDefined];
}

function coalescingDefault(first, second) {
  const [{ client: { chat: { completions: maybeClient } } = new OpenAI() }] = [
    { client: first ?? second },
  ];
  const [{ client: { chat: { completions: localClient } } = new OpenAI() }] = [
    { client: first ?? localElement },
  ];
  const [{ client: { chat: { completions: sdkClient } } = new OpenAI() }] = [
    { client: null ?? undefined },
  ];
  const [{ client: { chat: { completions: leftClient } } = new OpenAI() }] = [
    { client: localElement ?? undefined },
  ];
  void [maybeClient, localClient, sdkClient, leftClient];
}
