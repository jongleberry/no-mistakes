import OpenAI from "openai";

const localClient = { chat: { completions: { create() {} } } };
const local = { [0]: localClient };
local[0].chat.completions.create();

const clients = { [0]: new OpenAI() };
clients[0].chat.completions.create();
const bigIntKey = { 0n: new OpenAI() };
bigIntKey["0"].chat.completions.create();

const dynamicKey = { [key]: localClient };
dynamicKey[0].chat.completions.create();

bigIntKey[0n].chat.completions.create();
const { [0n]: { chat: { completions } } } = bigIntKey;

const booleanLocal = { [true]: localClient };
booleanLocal[true].chat.completions.create();
const booleanSdk = { [false]: new OpenAI() };
booleanSdk[false].chat.completions.create();

const localKey = "client";
const constantLocal = { [localKey]: localClient };
constantLocal.client.chat.completions.create();
const constantSdk = { [localKey]: new OpenAI() };
constantSdk.client.chat.completions.create();
