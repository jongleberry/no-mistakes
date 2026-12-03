import OpenAI from "openai";

const clients = [{}];
const alias = (0, clients);
alias[0] = new OpenAI();
clients[0].chat.completions.create();

const untouched = [new OpenAI()];
const other = (untouched, [{}]);
other[0] = {};
untouched[0].chat.completions.create();

const swapped = [{}, new OpenAI()];
(Date.now(), swapped).reverse();
swapped[0].chat.completions.create();

const computed = [{}];
const method = flag ? "fill" : "slice";
computed[method](new OpenAI());
computed[0].chat.completions.create();

const holder = { client: { chat: { completions: { create() {} } } } };
for (holder.client in {}) {}
holder.client.chat.completions.create();

const rows = [flag ? [new OpenAI()] : [{}]];
rows[0][0].chat.completions.create();

const localRows = [[{ chat: { completions: {} } }, []]];
const tail = localRows[0][1];
tail.reverse();
for (const [{ chat: { completions } }] of localRows) {}

const localComputed = [
  {
    chat: { completions: { create() {} } },
    [(Date.now(), "metadata")]: "value",
  },
];
localComputed[0].chat.completions.create();

const conditionalClients = flag ? [new OpenAI()] : [new OpenAI()];
conditionalClients[0].chat.completions.create();

const conditionalRow = flag ? [new OpenAI()] : [new OpenAI()];
const conditionalMatrix = [conditionalRow];
conditionalMatrix[0][0].chat.completions.create();

const conditionalLocal = flag ? [localComputed[0]] : [{}];
conditionalLocal[0]?.chat?.completions?.create?.();

const rewrittenConditional = flag ? [{}] : [{}];
rewrittenConditional[0] = new OpenAI();
rewrittenConditional[0].chat.completions.create();

const metadataRows = [{}];
metadataRows[(Date.now(), "metadata")] = true;
metadataRows[0]?.chat?.completions?.create?.();

const rewrittenRows = [{}];
rewrittenRows[(Date.now(), 0)] = new OpenAI();
rewrittenRows[0]?.chat?.completions?.create?.();

const rewrittenChats = [{}];
rewrittenChats[0] = getChat();
rewrittenChats[0]?.completions?.create?.();
const opaqueChats = [getChat()];
opaqueChats[0]?.completions?.create?.();
const localChats = [{}];
localChats[0]?.completions?.create?.();

const nullishRows = null ?? [new OpenAI()];
nullishRows[0].chat.completions.create();
const definedRows = [{}] ?? [new OpenAI()];
definedRows[0]?.chat?.completions?.create?.();
const maybeRows = getRows() ?? [new OpenAI()];
maybeRows[0]?.chat?.completions?.create?.();

const destructuredClients = [{}, {}];
const [writtenClient] = destructuredClients;
writtenClient.chat = new OpenAI().chat;
destructuredClients[0]?.chat?.completions?.create?.();
destructuredClients[1]?.chat?.completions?.create?.();

(await [new OpenAI()])[0].chat.completions.create();
const awaitedClients = await [new OpenAI()];
awaitedClients[0].chat.completions.create();
const writtenAwaitedClients = await [{}];
writtenAwaitedClients[0] = new OpenAI();
writtenAwaitedClients[0]?.chat?.completions?.create?.();
const untouchedAwaitedClients = await [{}, new OpenAI()];
untouchedAwaitedClients[1] = {};
untouchedAwaitedClients[0]?.chat?.completions?.create?.();

new (require("other-sdk").Client)().chat.completions.create();
const OtherClient = require("other-sdk").Client;
new OtherClient().chat.completions.create();

const conditionalChats = flag ? [new OpenAI().chat] : [{}];
conditionalChats[0]?.completions?.create?.();
const conditionalOpaque = flag ? [getChat()] : [{}];
conditionalOpaque[0]?.completions?.create?.();
const nullishChats = getRows() ?? [new OpenAI().chat];
nullishChats[0]?.completions?.create?.();
const numericObject = { 0: getChat() };
numericObject[0]?.completions?.create?.();

const conditionalWrittenChats = flag ? [{}] : [{}];
conditionalWrittenChats[0] = new OpenAI().chat;
conditionalWrittenChats[0]?.completions?.create?.();
const nullishWrittenChats = [{}] ?? getRows();
nullishWrittenChats[0] = new OpenAI().chat;
nullishWrittenChats[0]?.completions?.create?.();
const numericWrittenChats = flag ? { 0: {} } : { 0: {} };
numericWrittenChats[0] = getChat();
numericWrittenChats[0]?.completions?.create?.();

const inheritedSdkSlot = [new OpenAI()] ?? getRows();
const savedSdkSlot = inheritedSdkSlot[0];
savedSdkSlot.chat.completions.create();
const inheritedLocalSlot = [{}] ?? getRows();
const savedLocalSlot = inheritedLocalSlot[0];
savedLocalSlot?.chat?.completions?.create?.();

const wrappedOpaqueChat = [{ client: getChat() }];
wrappedOpaqueChat[0].client?.completions?.create?.();
const wrappedLocalChat = [{ client: {} }];
wrappedLocalChat[0].client?.completions?.create?.();

const holderOfChats = { clients: [new OpenAI().chat] };
holderOfChats.clients[0] = getChat();
holderOfChats.clients[0]?.completions?.create?.();
const holdersInRows = [{ client: {} }];
holdersInRows[0].client = new OpenAI().chat;
holdersInRows[0].client?.completions?.create?.();

const dynamicChats = [[new OpenAI().chat]];
dynamicChats[index][0]?.completions?.create?.();
const writtenOuterChats = [[new OpenAI().chat]];
writtenOuterChats[0] = getRows();
writtenOuterChats[0][0]?.completions?.create?.();

const holderWithLength = flag ? { client: {} } : { client: {} };
holderWithLength.length = 0;
holderWithLength.client?.chat?.completions?.create?.();

const thenable = {
  client: new OpenAI(),
  then(resolve) {
    resolve({ client: {} });
  },
};
const resolvedThenable = await thenable;
resolvedThenable.client?.chat?.completions?.create?.();

const opaqueNullishChats = loadChats() ?? [{}];
opaqueNullishChats[0]?.completions?.create?.();
const opaqueConditionalChats = flag ? loadChats() : [{}];
opaqueConditionalChats[0]?.completions?.create?.();
const localConditionalChats = flag ? [{}] : [{}];
localConditionalChats[0]?.completions?.create?.();

const knownNullishAwaited = await (null ?? [new OpenAI()]);
knownNullishAwaited[0].chat.completions.create();
const knownNullishSource = null ?? [{}];
const awaitedKnownNullishAlias = await knownNullishSource;
awaitedKnownNullishAlias[0] = new OpenAI();
knownNullishSource[0]?.chat?.completions?.create?.();

let assignedClients;
(assignedClients = [new OpenAI()])[0].chat.completions.create();
(assignedClients = [{}])[0]?.chat?.completions?.create?.();

const partlyKnownAwaited = await (flag ? [new OpenAI().chat] : loadChats());
partlyKnownAwaited[0]?.completions?.create?.();
const partlyKnownThenable = await (flag ? [{}] : thenable);
partlyKnownThenable[0]?.completions?.create?.();

const deepChat0 = [loadChats()];
const deepChat1 = deepChat0;
const deepChat2 = deepChat1;
const deepChat3 = deepChat2;
const deepChat4 = deepChat3;
const deepChat5 = deepChat4;
const deepChat6 = deepChat5;
const deepChat7 = deepChat6;
deepChat7[0]?.completions?.create?.();

const namedMixedAwaitSource = flag ? [new OpenAI().chat] : loadChats();
const namedMixedAwait = await namedMixedAwaitSource;
namedMixedAwait[0]?.completions?.create?.();

const trackedAwaitInput = flag ? [{}, {}] : [{}, {}];
const trackedAwaitOutput = await trackedAwaitInput;
trackedAwaitInput[0] = new OpenAI();
trackedAwaitOutput[0]?.chat?.completions?.create?.();
trackedAwaitOutput[1]?.chat?.completions?.create?.();

const nullishAliasSource = [{}, new OpenAI()];
const nullishAlias = nullishAliasSource ?? [];
nullishAlias[0] = new OpenAI();
nullishAliasSource[0]?.chat?.completions?.create?.();
nullishAliasSource[1].chat.completions.create();

const deepChat8 = deepChat7;
deepChat8[0]?.completions?.create?.();

const nestedNamedProperty = [[]];
nestedNamedProperty[0].chat = new OpenAI().chat;
nestedNamedProperty[0].chat.completions.create();
const untouchedNamedProperty = [[]];
untouchedNamedProperty[0]?.chat?.completions?.create?.();

let ordinaryHolder;
(ordinaryHolder = { client: new OpenAI() }).client.chat.completions.create();

import externallyOwnedClients from "./unavailable-clients.mjs";
import loadExternallyOwnedClients from "./unavailable-factory.mjs";
externallyOwnedClients[0] = new OpenAI();
externallyOwnedClients[0].chat.completions.create();
externallyOwnedClients[1]?.chat?.completions?.create?.();
const factoryOwnedClients = loadExternallyOwnedClients();
factoryOwnedClients[0] = new OpenAI();
factoryOwnedClients[0].chat.completions.create();

import externallyOwnedClientRows from "./unavailable-client-rows.mjs";
externallyOwnedClientRows[0].unshift(new OpenAI());
externallyOwnedClientRows[0][0].chat.completions.create();
externallyOwnedClientRows[1][0]?.chat?.completions?.create?.();

const awaitedInlineLeft = [{}, {}];
const awaitedInlineRight = [{}, {}];
const awaitedInlineAlias = await (flag ? awaitedInlineLeft : awaitedInlineRight);
awaitedInlineAlias[0] = new OpenAI();
awaitedInlineLeft[0]?.chat?.completions?.create?.();
awaitedInlineRight[0]?.chat?.completions?.create?.();
awaitedInlineLeft[1]?.chat?.completions?.create?.();

const awaitedNamedLeft = [{}, {}];
const awaitedNamedRight = [{}, {}];
const awaitedNamedSelection = flag ? awaitedNamedLeft : awaitedNamedRight;
const awaitedNamedAlias = await awaitedNamedSelection;
awaitedNamedAlias[0] = new OpenAI();
awaitedNamedLeft[0]?.chat?.completions?.create?.();
awaitedNamedRight[0]?.chat?.completions?.create?.();
awaitedNamedRight[1]?.chat?.completions?.create?.();

import externallyReordered from "./unavailable-reordered.mjs";
externallyReordered.reverse();
externallyReordered[0]?.chat?.completions?.create?.();
import externallyChanged from "./unavailable-changed.mjs";
externallyChanged[0] = new OpenAI();
externallyChanged[0].chat.completions.create();
externallyChanged[index]?.chat?.completions?.create?.();
externallyChanged[1]?.chat?.completions?.create?.();
import externallyOwnedGroup from "./unavailable-group.mjs";
externallyOwnedGroup.clients[0] = new OpenAI();
externallyOwnedGroup.clients[index]?.chat?.completions?.create?.();
externallyOwnedGroup.clients[1]?.chat?.completions?.create?.();

const maybeChosenRows = [{}, {}];
const maybeSelectedRows = getRows() ?? maybeChosenRows;
maybeSelectedRows[0] = new OpenAI();
maybeChosenRows[0]?.chat?.completions?.create?.();
maybeChosenRows[1]?.chat?.completions?.create?.();

const chatsFromUnknownSpread = [{ ...getChat() }];
chatsFromUnknownSpread[0].completions.create();
const chatsFromKnownLocal = [{ completions: { create() {} } }];
chatsFromKnownLocal[0].completions.create();

const directlyHeldClients = [
  { chat: { completions: { create() {} } } },
  { chat: { completions: { create() {} } } },
];
const directHolder = [directlyHeldClients];
directHolder[0][0].chat = new OpenAI().chat;
directHolder[0][1].label = "unrelated";
directlyHeldClients[0].chat.completions.create();
directlyHeldClients[1].chat.completions.create();

const nullableSourceRows = [{}, new OpenAI()];
const nullableRowsChoice = flag ? nullableSourceRows : null;
const nullableRowsAlias = nullableRowsChoice ?? [];
nullableRowsAlias[0] = new OpenAI();
nullableSourceRows[0]?.chat?.completions?.create?.();
nullableSourceRows[1].chat.completions.create();

const opaqueSourceRows = [new OpenAI(), {}];
const opaqueRowsChoice = flag ? opaqueSourceRows : loadRows();
const opaqueRowsAlias = opaqueRowsChoice ?? [];
opaqueRowsAlias[0] = {};
opaqueSourceRows[0]?.chat?.completions?.create?.();
opaqueSourceRows[1]?.chat?.completions?.create?.();

import importedAliasSource from "./aliased-array.mjs";
const importedAliasRead = importedAliasSource;
importedAliasSource[0] = new OpenAI();
importedAliasRead[0]?.chat?.completions?.create?.();
importedAliasRead[index]?.chat?.completions?.create?.();
importedAliasRead[1]?.chat?.completions?.create?.();

import standaloneImportedRows from "./standalone-imported-rows.mjs";
const standaloneImportedAlias = standaloneImportedRows;
standaloneImportedAlias.unshift(new OpenAI());
const [{ chat: { completions: standaloneCompletions } }] = standaloneImportedRows;
standaloneCompletions.create();

const deletedLocalChat = { chat: new OpenAI().chat };
delete deletedLocalChat.chat;
deletedLocalChat.chat?.completions.create();

const sequenceRead = { client: new OpenAI() };
sequenceRead[(recordKey(), "client")].chat.completions.create();

const beforeSpreadHolderRows = [{}];
const afterSpreadHolderRows = [{}];
const holdersWithSpread = [beforeSpreadHolderRows, , ...extraHolders, afterSpreadHolderRows];
holdersWithSpread[0][0] = new OpenAI();
beforeSpreadHolderRows[0]?.chat?.completions?.create?.();
afterSpreadHolderRows[0]?.chat?.completions?.create?.();

const twiceAwaitedRows = await (await [new OpenAI()]);
twiceAwaitedRows[0].chat.completions.create();

const knownAlternativeRows = flag ? [new OpenAI()] : [new OpenAI()];
const nestedAlternativeRows = flag ? knownAlternativeRows : knownAlternativeRows;
nestedAlternativeRows[0].chat.completions.create();

const { client: { chat: { completions: maybeConditionalCompletion } } = new OpenAI() } = flag
  ? { client: new OpenAI() }
  : { client: loadClient() };
void maybeConditionalCompletion;
const { client: { chat: { completions: localConditionalCompletion } } } = flag
  ? { client: {} }
  : {};
void localConditionalCompletion;

import trimmedImports from "./trimmed-imports.mjs";
const trimAlias = trimmedImports;
trimAlias.pop();
trimAlias.shift();
trimAlias.splice(0, 1);
trimmedImports[0]?.chat?.completions?.create?.();
for (const { chat: { completions: poppedCompletions } } of trimmedImports) {
  poppedCompletions.create();
}

import replacedImports from "./replaced-imports.mjs";
replacedImports.splice(0, 1, new OpenAI());
replacedImports[0]?.chat?.completions?.create?.();

import unresolvedSpliceImports from "./unknown-splice-imports.mjs";
unresolvedSpliceImports.splice(...loadSpliceArguments());
unresolvedSpliceImports[0]?.chat?.completions?.create?.();

const localTrimmed = [new OpenAI()];
localTrimmed.pop();
localTrimmed[0]?.chat?.completions?.create?.();

const wholeObjectReceiver = null ?? { client: new OpenAI() };
wholeObjectReceiver.client.chat.completions.create();

const emptyArrayTarget = { client: { chat: { completions: { create() {} } } } };
for (emptyArrayTarget.client in []) {}
emptyArrayTarget.client.chat.completions.create();

const nonemptyArrayTarget = { client: { chat: { completions: { create() {} } } } };
for (nonemptyArrayTarget.client in [0]) {}
nonemptyArrayTarget.client.chat.completions.create();

const nestedRestRows = [new OpenAI(), new OpenAI(), new OpenAI()];
const [, ...[selectedRestClient]] = nestedRestRows;
selectedRestClient.chat = { completions: { create() {} } };
nestedRestRows[0].chat.completions.create();
nestedRestRows[1].chat.completions.create();
nestedRestRows[2].chat.completions.create();

const sequenceDelete = [new OpenAI()];
delete (touchArray(), sequenceDelete[0]);
sequenceDelete[0]?.chat?.completions?.create?.();

const directDelete = [new OpenAI()];
delete directDelete[0];
directDelete[0]?.chat?.completions?.create?.();

const interveningSdkRows = [{ box: new OpenAI().chat }];
interveningSdkRows[0].box.completions.create();

const overwrittenBoxRows = [{ box: new OpenAI().chat }];
overwrittenBoxRows[0] = loadRow();
overwrittenBoxRows[0].box.completions.create();

const interveningLocalRows = [{ box: { completions: { create() {} } } }];
interveningLocalRows[0].box.completions.create();

import importedRowsWithReorderedWrite from "./external-reordered-write.mjs";
importedRowsWithReorderedWrite[1] = new OpenAI();
importedRowsWithReorderedWrite.reverse();
importedRowsWithReorderedWrite[0].chat.completions.create();

import importedRowsWithDisjointWrite from "./external-disjoint-write.mjs";
importedRowsWithDisjointWrite[1] = new OpenAI();
importedRowsWithDisjointWrite[0]?.chat?.completions?.create?.();

import importedRowsWithMetadataReorder from "./external-metadata-reorder.mjs";
importedRowsWithMetadataReorder.label = "unrelated";
importedRowsWithMetadataReorder.reverse();
importedRowsWithMetadataReorder[0]?.chat?.completions?.create?.();

import importedRowsWithAliasedReorder from "./external-aliased-reorder.mjs";
const reorderAlias = importedRowsWithAliasedReorder;
importedRowsWithAliasedReorder[1].chat = new OpenAI().chat;
reorderAlias.reverse();
importedRowsWithAliasedReorder[0].chat.completions.create();

let missingAwaitedArm;
const knownAwaitedArm = [{}];
const nullableAwaitedChoice = flag ? missingAwaitedArm : knownAwaitedArm;
const nullableAwaitedAlias = (await nullableAwaitedChoice) ?? [];
nullableAwaitedAlias[0] = new OpenAI();
knownAwaitedArm[0]?.chat?.completions?.create?.();

let volatileAwaitedArm = [{}];
volatileAwaitedArm = loadRows();
const mixedAwaitedChoice = await (flag ? [new OpenAI()] : volatileAwaitedArm);
mixedAwaitedChoice[0]?.chat?.completions?.create?.();

import importedRowsWithAliasCycle from "./external-alias-cycle.mjs";
let cyclicReadAlias = importedRowsWithAliasCycle;
const sameCyclicAlias = cyclicReadAlias;
cyclicReadAlias = sameCyclicAlias;
importedRowsWithAliasCycle[0]?.chat?.completions?.create?.();

const boxedDepth0 = { rows: [new OpenAI().chat] };
const boxedDepth1 = boxedDepth0;
const boxedDepth2 = boxedDepth1;
const boxedDepth3 = boxedDepth2;
const boxedDepth4 = boxedDepth3;
const boxedDepth5 = boxedDepth4;
const boxedDepth6 = boxedDepth5;
const boxedDepth7 = boxedDepth6;
const boxedDepth8 = boxedDepth7;
boxedDepth6.rows[0].completions.create();
boxedDepth7.rows[0].completions.create();
boxedDepth8.rows[0].completions.create();

const editedSelectedSdk = new OpenAI();
const editedSelectedRows = [editedSelectedSdk];
editedSelectedSdk.chat = { completions: { create() {} } };
editedSelectedRows[0].chat.completions.create();

const labelSelectedSdk = new OpenAI();
const labelSelectedRows = [labelSelectedSdk];
labelSelectedSdk.label = "metadata";
labelSelectedRows[0].chat.completions.create();

import unrelatedCounter from "./external-counter.mjs";
unrelatedCounter.chat.completions++;
void unrelatedCounter.chat.completions;

import externalAssignedCounter from "./external-assigned-counter.mjs";
externalAssignedCounter.chat = new OpenAI().chat;
externalAssignedCounter.chat.completions.create();

import externalIndexedCounter from "./external-indexed-counter.mjs";
externalIndexedCounter[0].chat.completions++;
void externalIndexedCounter[0].chat.completions;

import insertedAndMovedRows from "./external-inserted-and-moved-rows.mjs";
insertedAndMovedRows[1].unshift(new OpenAI());
insertedAndMovedRows.reverse();
insertedAndMovedRows[0][0].chat.completions.create();

import insertionWithoutMove from "./external-insertion-without-move.mjs";
insertionWithoutMove[1].unshift(new OpenAI());
insertionWithoutMove[0][0]?.chat?.completions?.create?.();
insertionWithoutMove[1][0].chat.completions.create();

import * as utilityNamespace from "lodash-es";
utilityNamespace.fill([1], 0);
void utilityNamespace[key]?.chat?.completions;
const utilityAlias = utilityNamespace;
utilityAlias.fill([1], 0);
void utilityAlias[key]?.chat?.completions;

import * as externalRowsNamespace from "./external-rows-namespace.mjs";
externalRowsNamespace.rows.unshift(new OpenAI());
externalRowsNamespace.rows[0].chat.completions.create();
