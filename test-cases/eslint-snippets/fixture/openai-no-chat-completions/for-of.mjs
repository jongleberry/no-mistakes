import OpenAI from "openai";
import Anthropic from "@anthropic-ai/sdk";

function send(clients) {
  for (const { chat: { completions } } of clients) {
    completions.create({});
  }
}

const local = [{ chat: { completions: { create() {} } } }];
for (const { chat: { completions } } of local) {
  completions.create({});
}

const sdkList = [new OpenAI()];
for (const { chat: { completions } } of sdkList) {
  completions.create({});
}

const foreign = [new Anthropic()];
for (const { chat: { completions } } of foreign) {
  completions.create({});
}

const mixed = [new OpenAI(), local[0]];
for (const { chat: { completions } } of mixed) {
  completions.create({});
}

const client = new OpenAI();
for (const { completions } of [client.chat]) {
  completions.create({});
}

function* generated() {
  yield new OpenAI();
}
for (const { chat: { completions } } of generated()) {
  completions.create({});
}

function* chats() {
  yield client.chat;
}
for (const { completions } of chats()) {
  completions.create({});
}

function* localGenerated() {
  yield { chat: { completions: { create() {} } } };
}
for (const { chat: { completions } } of localGenerated()) {
  completions.create({});
}

function* delegated() {
  yield* generated();
}
for (const { chat: { completions } } of delegated()) {
  completions.create({});
}

function clients() {
  return [new OpenAI()];
}
for (const { chat: { completions } } of clients()) {
  completions.create({});
}

function localRows() {
  return [{ chat: { completions: { create() {} } } }];
}
for (const { chat: { completions } } of localRows()) {
  completions.create({});
}

const arrowClients = () => [new OpenAI()];
for (const { chat: { completions } } of arrowClients()) {
  completions.create({});
}

function either(flag) {
  return flag ? [new OpenAI()] : [];
}
for (const { chat: { completions } } of either()) {
  completions.create({});
}

const extra = [];
for (const { chat: { completions } } of [new OpenAI(), ...extra]) {
  completions.create({});
}

function read(batches) {
  for (const [{ chat: { completions } }] of batches) {
    completions.create({});
  }
}

for (const [{ chat: { completions: fromClient } }] of [new OpenAI()]) {
  fromClient.create({});
}

for (const [{ chat: { completions: nestedClient } }] of [[new OpenAI()]]) {
  nestedClient.create({});
}

const wrappedLocal = [[{ chat: { completions: { create() {} } } }]];
for (const [{ chat: { completions: nestedLocal } }] of wrappedLocal) {
  nestedLocal.create({});
}

for (const [[{ chat: { completions: deep } }]] of [[new OpenAI()]]) {
  void deep;
}

const extraRows = [];
for (const [{ chat: { completions: spreadRows } }] of [[new OpenAI()], ...extraRows]) {
  spreadRows.create({});
}

for (const [{ chat: { completions: none } }] of []) {
  none.create({});
}

for (const [{ chat: { completions: mixedRow } }] of [[new OpenAI()], new OpenAI()]) {
  mixedRow.create({});
}

for (const [{ chat: { completions: mixedInner } }] of [
  [new OpenAI()],
  [{ chat: { completions: { create() {} } } }],
]) {
  mixedInner.create({});
}

for (const [[{ chat: { completions: deepClient } }]] of [[[new OpenAI()]]]) {
  deepClient.create({});
}

const deepLocal = [[[{ chat: { completions: { create() {} } } }]]];
for (const [[{ chat: { completions: deepPlain } }]] of deepLocal) {
  deepPlain.create({});
}

function hiddenRows() {
  return [[[new OpenAI()]]];
}
for (const [[{ chat: { completions: hiddenDeep } }]] of hiddenRows()) {
  hiddenDeep.create({});
}

const safeClient = { chat: { completions: { create() {} } } };
for (const {
  client: { chat: { completions: definedDefault } } = new OpenAI(),
} of [{ client: safeClient }]) {
  definedDefault.create();
}

for (const [[{ chat: { completions: deepDefinedDefault } } = new OpenAI()]] of [[[safeClient]]]) {
  deepDefinedDefault.create();
}

for (const {
  client: { chat: { completions: partialDefault } } = new OpenAI(),
} of [{ client: safeClient }, {}]) {
  partialDefault.create();
}

for (const {
  client: { chat: { completions: spreadDefault } } = new OpenAI(),
} of [{ client: safeClient }, ...unknownRows]) {
  spreadDefault.create();
}

for (const {
  client: { chat: { completions: emptyDefault } } = new OpenAI(),
} of []) {
  emptyDefault.create();
}

export function readLocalConstructor(LocalList) {
  for (const { chat: { completions } } of new LocalList()) {
    completions.create();
  }
}

export function readOpaque(iterable) {
  for (const yielded of iterable) {
    yielded.chat.completions.create({});
  }
}

import mutableRows from "./clients.mjs";

mutableRows[0] = new OpenAI();
for (const yielded of mutableRows) {
  yielded.chat.completions.create({});
}

for (const row of [{ chat: { completions: { create() {} } } }]) {
  row.chat.completions.create({});
}

for (const row of [new OpenAI()]) {
  row.chat.completions.create({});
}

const writtenRows = [{ chat: { completions: { create() {} } } }];
writtenRows[0] = new OpenAI();
for (const row of writtenRows) {
  row.chat.completions.create({});
}

import { loadClients } from "openai";

for (const yielded of loadClients()) {
  yielded.chat.completions.create({});
}

const alteredList = mutableRows;
for (const yielded of alteredList) {
  yielded.chat.completions.create({});
}
