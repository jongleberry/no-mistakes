import OpenAI from "openai";

for (const [
  [_ignored],
  [
    {
      chat: { completions },
    },
  ],
] of [[[{}], [new OpenAI()]]]) {
  completions.create({});
}

const local = { chat: { completions: { create() {} } } };
const rows = [
  [[new OpenAI()], [local]],
  [[new OpenAI()], [local]],
];
for (const [
  [
    {
      chat: { completions },
    },
  ],
  [
    {
      chat: { completions: localCompletions },
    },
  ],
] of rows) {
  completions.create({});
  localCompletions.create({});
}

for (const [
  {
    chat: { completions },
  },
  [
    [
      {
        chat: { completions: nested },
      },
    ],
  ],
] of [[new OpenAI(), [[new OpenAI()]]]]) {
  completions.create({});
  nested.create({});
}

export function send(hidden) {
  for (const [
    [
      {
        chat: { completions },
      },
    ],
    [
      {
        chat: { completions: localCompletions },
      },
    ],
    [
      {
        chat: { completions: sdkCompletions },
      },
    ],
  ] of [[hidden, [local], [new OpenAI()]]]) {
    completions.create({});
    localCompletions.create({});
    sdkCompletions.create({});
  }
}

for (const [
  [
    ,
    {
      chat: { completions },
    },
  ],
  [
    {
      chat: { completions: mixed },
    },
  ],
] of [
  [[local, new OpenAI()], [new OpenAI()]],
  [[local, new OpenAI()], [local]],
]) {
  completions.create({});
  mixed.create({});
}

for (const [
  ignored,
  ...[
    [
      {
        chat: { completions },
      },
    ],
  ]
] of [[local, [new OpenAI()]]]) {
  void ignored;
  completions.create({});
}

for (const [{ chat: { completions } } = new OpenAI()] of [[]]) {
  completions.create({});
}

for (const [
  ...{
    0: {
      chat: { completions: restObj },
    },
  }
] of [[new OpenAI()]]) {
  void restObj;
}

for (const [
  [
    {
      chat: { completions: shortRow },
    },
  ],
] of [[]]) {
  void shortRow;
}

const writtenRows = [[[local], [local]]];
writtenRows[0][1][0] = new OpenAI();
for (const [
  [
    {
      chat: { completions: safeFirst },
    },
  ],
  [
    {
      chat: { completions: overwrittenSecond },
    },
  ],
] of writtenRows) {
  safeFirst.create({});
  overwrittenSecond.create({});
}

const pickRow = false;
for (const [
  [
    {
      chat: { completions: conditionalRow },
    },
  ],
] of [pickRow ? [[new OpenAI()]] : [[local]]]) {
  conditionalRow.create({});
}

const truncatedRows = [[new OpenAI()]];
truncatedRows.length = 0;
for (const [
  {
    chat: { completions: truncatedRow },
  },
] of truncatedRows) {
  truncatedRow.create({});
}

for (const [
  [
    {
      chat: { completions: scalarRow },
    },
  ],
] of [[0]]) {
  scalarRow.create({});
}

const reorderedRow = [local, new OpenAI()];
for (const [
  [
    {
      chat: { completions: reorderedItem },
    },
  ],
] of [[reorderedRow]]) {
  reorderedItem.create({});
}
reorderedRow.reverse();

for (const [
  ignoredVoid,
  [
    {
      chat: { completions: voidArrayDefault },
    },
  ] = [new OpenAI()],
  { chat: { completions: undefLeafDefault } } = new OpenAI(),
] of [[local, void 0, undefined]]) {
  void ignoredVoid;
  voidArrayDefault.create({});
  undefLeafDefault.create({});
}

const grownRows = [[local]];
grownRows[1] = [new OpenAI()];
for (const [
  {
    chat: { completions: grown },
  },
] of grownRows) {
  grown.create({});
}

const untouchedSiblingRows = [[local]];
for (const [
  {
    chat: { completions: untouched },
  },
] of untouchedSiblingRows) {
  untouched.create({});
}

const updatedRows = [[[local], [local]]];
updatedRows[0][0] = [new OpenAI()];
for (const [
  [
    {
      chat: { completions: updatedFirst },
    },
  ],
  [
    {
      chat: { completions: untouchedSecond },
    },
  ],
] of updatedRows) {
  updatedFirst.create({});
  untouchedSecond.create({});
}

for (const [
  [
    {
      chat: { completions: iterObj },
    },
  ],
] of [
  [
    {
      *[Symbol.iterator]() {
        yield new OpenAI();
      },
    },
  ],
]) {
  iterObj.create({});
}

for (const [
  [
    {
      chat: { completions: plainObj },
    },
  ],
] of [[{ label: "safe" }]]) {
  plainObj.create({});
}

for (const [
  [
    {
      chat: { completions: iterClass },
    },
  ],
] of [
  [
    class {
      static *[Symbol.iterator]() {
        yield new OpenAI();
      }
    },
  ],
]) {
  iterClass.create({});
}

for (const [
  [
    {
      chat: { completions: plainClass },
    },
  ],
] of [
  [
    class {
      static kind = "safe";
      method() {}
    },
  ],
]) {
  plainClass.create({});
}

const iterablePrototype = {
  *[Symbol.iterator]() {
    yield new OpenAI();
  },
};
for (const [[{ chat: { completions } }]] of [[{ "__proto__": iterablePrototype }]]) {
  void completions;
}

import { URL } from "node:url";
const external = new URL("https://example.com");
for (const [[{ chat: { completions } }]] of [[new URL("https://example.com")], [external]]) {
  void completions;
}

const externalAlias0 = URL;
const externalAlias1 = externalAlias0;
const externalAlias2 = externalAlias1;
const externalAlias3 = externalAlias2;
const externalAlias4 = externalAlias3;
const externalAlias5 = externalAlias4;
const externalAlias6 = externalAlias5;
const externalAlias7 = externalAlias6;
const externalAlias8 = externalAlias7;
for (const [[{ chat: { completions } }]] of [externalAlias8.items]) {
  void completions;
}

import editedStore from "edited-store";
import untouchedStore from "untouched-store";
editedStore.rows[0] = [new OpenAI()];
for (const [
  [
    {
      chat: { completions },
    },
  ],
] of [editedStore.rows]) {
  void completions;
}
editedStore.label = "local metadata";
for (const [
  [
    {
      chat: { completions },
    },
  ],
] of [editedStore.untouched]) {
  void completions;
}
for (const [
  [
    {
      chat: { completions },
    },
  ],
] of [untouchedStore.rows]) {
  void completions;
}

const extendedRows = [[[{}]]];
const growthHolder = [extendedRows];
const growthAlias = growthHolder;
growthAlias[0][1] = [[new OpenAI()]];
for (const [
  [
    {
      chat: { completions },
    },
  ],
] of extendedRows) {
  void completions;
}

const unchangedRows = [[[{}]]];
const siblingHolder = [unchangedRows];
const siblingAlias = siblingHolder;
siblingAlias[1] = [[[new OpenAI()]]];
for (const [
  [
    {
      chat: { completions },
    },
  ],
] of unchangedRows) {
  void completions;
}

const customIteratorRows = [[{}]];
customIteratorRows[0][0][Symbol.iterator] = function* () {
  yield new OpenAI();
};
for (const [
  [
    {
      chat: { completions },
    },
  ],
] of customIteratorRows) {
  void completions;
}

const labeledRows = [[{}]];
labeledRows[0][0].label = "local metadata";
for (const [
  [
    {
      chat: { completions },
    },
  ],
] of labeledRows) {
  void completions;
}

const editedRowsAlias = editedStore.rows;
for (const [[{ chat: { completions } }]] of [editedRowsAlias]) {
  void completions;
}
import mutatedStore from "mutated-store";
mutatedStore.rows.unshift(new OpenAI());
for (const [[{ chat: { completions } }]] of [mutatedStore.rows]) {
  void completions;
}
const untouchedRowsAlias = untouchedStore.rows;
for (const [[{ chat: { completions } }]] of [untouchedRowsAlias]) {
  void completions;
}

import directRows from "./direct-rows.js";
import aliasedRows from "aliased-rows";
import unmodifiedRows from "unmodified-rows";
directRows.push(new OpenAI());
const aliasedRowsBinding = aliasedRows;
aliasedRowsBinding.push(new OpenAI());
for (const { chat: { completions } } of directRows) {
  void completions;
}
for (const { chat: { completions } } of aliasedRows) {
  void completions;
}
for (const { chat: { completions } } of unmodifiedRows) {
  void completions;
}
for (const [[{ chat: { completions } }]] of await [[[new OpenAI()]]]) {
  void completions;
}

const siblingDefaultRows = [[{}, {}]];
siblingDefaultRows[0][1] = {};
for (const [{ chat: { completions } } = new OpenAI()] of siblingDefaultRows) {
  void completions;
}
const selectedDefaultRows = [[{}, {}]];
selectedDefaultRows[0][0] = {};
for (const [{ chat: { completions } } = new OpenAI()] of selectedDefaultRows) {
  void completions;
}
const missingDefaultRows = [[, {}]];
for (const [{ chat: { completions } } = new OpenAI()] of missingDefaultRows) {
  void completions;
}

const awaitedSiblingRows = await [[[{}], [new OpenAI()]]];
for (const [[ignored], [{ chat: { completions } }]] of awaitedSiblingRows) {
  void [ignored, completions];
}
const updatedAwaitedRows = await [[[{}], [{}]]];
updatedAwaitedRows[0][1][0] = new OpenAI();
for (const [[ignored], [{ chat: { completions } }]] of updatedAwaitedRows) {
  void [ignored, completions];
}

import insertedRows from "inserted-rows";
import untouchedImportedRows from "untouched-imported-rows";
import labeledImportedRows from "labeled-imported-rows";
const insertedRow = insertedRows[0];
insertedRow.unshift(new OpenAI());
labeledImportedRows.metadata.sort();
for (const [[{ chat: { completions } }]] of insertedRows) {
  void completions;
}
for (const [[{ chat: { completions } }]] of untouchedImportedRows) {
  void completions;
}
for (const [[{ chat: { completions } }]] of labeledImportedRows) {
  void completions;
}

const clientsBeforeAwait = [{}];
const awaitedClientAlias = await clientsBeforeAwait;
awaitedClientAlias[0] = new OpenAI();
clientsBeforeAwait[0]?.chat?.completions?.create?.();

const clientsBeforeDirectAlias = [{}];
const directClientAlias = clientsBeforeDirectAlias;
directClientAlias[0] = new OpenAI();
clientsBeforeDirectAlias[0]?.chat?.completions?.create?.();

const siblingPropertyDefaultRows = [[{ x: { chat: { completions: {} } } }]];
siblingPropertyDefaultRows[0][1] = 0;
for (const [{ x: { chat: { completions } } = new OpenAI() }] of siblingPropertyDefaultRows) {
  void completions;
}
const selectedPropertyDefaultRows = [[{ x: { chat: { completions: {} } } }]];
selectedPropertyDefaultRows[0][0].x = undefined;
for (const [{ x: { chat: { completions } } = new OpenAI() }] of selectedPropertyDefaultRows) {
  void completions;
}
const someMissingPropertyDefaultRows = [[{ x: { chat: { completions: {} } } }], [{}]];
for (const [{ x: { chat: { completions } } = new OpenAI() }] of someMissingPropertyDefaultRows) {
  void completions;
}

import reorderedExternalRows from "./local-rows.mjs";
reorderedExternalRows.reverse();
for (const { chat: { completions } } of reorderedExternalRows) {
  void completions;
}
for (const [[{ chat: { completions } }]] of reorderedExternalRows) {
  void completions;
}
const [{ chat: { completions: reorderedAtIndex } }] = reorderedExternalRows;
void reorderedAtIndex;

import reorderedExternalSiblings from "./local-sibling-rows.mjs";
const reorderedExternalSibling = reorderedExternalSiblings[0];
reorderedExternalSibling.reverse();
for (const [[{ chat: { completions } }]] of reorderedExternalSiblings) {
  void completions;
}

const awaitedConditionalSdk = flag ? [new OpenAI()] : [new OpenAI()];
const awaitedConditionalSdkAlias = await awaitedConditionalSdk;
awaitedConditionalSdkAlias[0] = {};
awaitedConditionalSdk[0]?.chat?.completions?.create?.();

const awaitedConditionalLocal = flag ? [{}] : [{}];
const awaitedConditionalLocalAlias = await awaitedConditionalLocal;
awaitedConditionalLocalAlias[0] = new OpenAI();
awaitedConditionalLocal[0]?.chat?.completions?.create?.();

const siblingMetadataRows = [[[{}], [{ chat: { completions: {} } }]]];
siblingMetadataRows[0][1][0].label = 1;
siblingMetadataRows[0][1][0].chat.label = 2;
for (const [[ignored], [{ label, chat: { completions } }]] of siblingMetadataRows) {
  void [ignored, label, completions];
}

const siblingChatRows = [[[{}], [{ chat: { completions: {} } }]]];
siblingChatRows[0][1][0].chat = new OpenAI().chat;
for (const [[ignored], [{ chat: { completions } }]] of siblingChatRows) {
  void [ignored, completions];
}

import replacedExternalRows from "./local-replaced-rows.mjs";
replacedExternalRows[0] = new OpenAI();
const [{ chat: { completions: replacedAtIndex } }] = replacedExternalRows;
void replacedAtIndex;

import insertedOneLevelRows from "./local-inserted-one-level-rows.mjs";
import untouchedOneLevelRows from "./local-untouched-one-level-rows.mjs";
insertedOneLevelRows[0].unshift(new OpenAI());
for (const [{ chat: { completions } }] of insertedOneLevelRows) {
  void completions;
}
for (const [{ chat: { completions } }] of untouchedOneLevelRows) {
  void completions;
}
for (const [{ chat: { completions } }] of reorderedExternalRows) {
  void completions;
}

import makeLocalClient from "./local-client-factory.mjs";
const changedSelectedClient = makeLocalClient();
changedSelectedClient.chat = new OpenAI().chat;
for (const [[{ chat: { completions } }]] of [[[changedSelectedClient]]]) {
  void completions;
}
const untouchedSelectedClient = makeLocalClient();
for (const [[{ chat: { completions } }]] of [[[untouchedSelectedClient]]]) {
  void completions;
}
const labeledSelectedClient = makeLocalClient();
labeledSelectedClient.label = "other";
for (const [[{ label, chat: { completions } }]] of [[[labeledSelectedClient]]]) {
  void [label, completions];
}

for (const [[{ chat: { completions } }]] of [[[{ chat: new OpenAI().chat }]]]) {
  void completions;
}
const getterWrapper = {
  get chat() {
    return loadChat();
  },
};
for (const [[{ chat: { completions } }]] of [[[getterWrapper]]]) {
  void completions;
}
for (const [[{ chat: { completions } }]] of [[[{ chat: { completions: {} } }]]]) {
  void completions;
}

const sdkWrappedRow = [{ chat: new OpenAI().chat }];
const localWrappedRow = [{ chat: { completions: {} } }];
for (const [[{ chat: { completions } }]] of [[sdkWrappedRow], [sdkWrappedRow]]) {
  void completions;
}
for (const [[{ chat: { completions } }]] of [[sdkWrappedRow], [localWrappedRow]]) {
  void completions;
}
for (const [[{ chat: { completions } }]] of [[localWrappedRow], [localWrappedRow]]) {
  void completions;
}

const presentDefaultRow = [{ client: {} }];
const missingDefaultRow = [{}];
for (const [[{ client: { chat: { completions } } = new OpenAI() }]] of [
  [presentDefaultRow],
  [missingDefaultRow],
]) {
  void completions;
}
for (const [[{ client: { chat: { completions } } = new OpenAI() }]] of [
  [presentDefaultRow],
  [presentDefaultRow],
]) {
  void completions;
}
for (const [[{ client: { chat: { completions } } = new OpenAI() }]] of [
  [missingDefaultRow],
  [missingDefaultRow],
]) {
  void completions;
}
const opaqueDefaultRow = [loadClientWrapper()];
for (const [[{ client: { chat: { completions } } = new OpenAI() }]] of [
  [missingDefaultRow],
  [opaqueDefaultRow],
]) {
  void completions;
}
const mixedSlotDefaultRows = [[{}], [, {}]];
for (const [{ chat: { completions } } = new OpenAI()] of mixedSlotDefaultRows) {
  void completions;
}

const editedFallbackClient = new OpenAI();
editedFallbackClient.chat = { completions: { create() {} } };
for (const [{ chat: { completions } } = editedFallbackClient] of [[]]) {
  void completions;
}
const labeledFallbackClient = new OpenAI();
labeledFallbackClient.label = "local metadata";
for (const [{ chat: { completions } } = labeledFallbackClient] of [[]]) {
  void completions;
}

const editedConditionalClient = new OpenAI();
editedConditionalClient.chat = { completions: { create() {} } };
const untouchedConditionalClient = new OpenAI();
for (const [{ chat: { completions } }] of [[flag ? editedConditionalClient : untouchedConditionalClient]]) {
  void completions;
}
for (const [{ chat: { completions } }] of [[flag ? untouchedConditionalClient : untouchedConditionalClient]]) {
  void completions;
}

const changedLoopMember = { client: new OpenAI() };
changedLoopMember.client.chat = { completions: { create() {} } };
for (const [{ chat: { completions } }] of [[changedLoopMember.client]]) {
  void completions;
}
const untouchedLoopMember = { client: new OpenAI() };
for (const [{ chat: { completions } }] of [[untouchedLoopMember.client]]) {
  void completions;
}

for (const [{ ...restClient }] of [[new OpenAI()]]) {
  void restClient;
}
for (const [{ ...restLocal }] of [[{ label: "local" }]]) {
  void restLocal;
}

import externallyReorderedNestedRows from "./external-reordered-nested-rows.mjs";
externallyReorderedNestedRows[0].reverse();
for (const [{ chat: { completions } }] of externallyReorderedNestedRows) {
  void completions;
}
for (const [[{ chat: { completions } }]] of externallyReorderedNestedRows) {
  void completions;
}

import externallyInsertedNestedRows from "./external-inserted-nested-rows.mjs";
externallyInsertedNestedRows[1].unshift(new OpenAI());
externallyInsertedNestedRows.reverse();
for (const [{ chat: { completions } }] of externallyInsertedNestedRows) {
  void completions;
}
