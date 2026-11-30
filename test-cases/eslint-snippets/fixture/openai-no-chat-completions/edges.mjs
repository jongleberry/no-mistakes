import OpenAI from "openai";

const client = new OpenAI();
const flag = true;
client.chat[tag()].create({});
const { method } = { method: "completions" };
client.chat[method].create({});
const key = "completions";
const { [key]: taken } = client.chat;
const indexKey = 1;
const { [indexKey]: index } = client.chat;
const { [1]: literalIndex } = client.chat;
const { [true]: flagKey } = client.chat;
const { ["completions"]: named } = client.chat;
const { [tag()]: called } = client.chat;
void flagKey;
void named;
void called;
void index;
void literalIndex;
const { 1: numeric } = client;
void numeric;
const { responses } = client;
responses.chat.completions.create();
const picked = flag ? client.chat : client.responses;
picked.completions.create({});
const mod = await import("@anthropic-ai/sdk");
new mod.default().chat.completions.create({});
(function () { return new OpenAI(); })().chat.completions.create({});
const Ctor = class extends OpenAI {};
new Ctor().chat.completions.create({});
const Also = class extends OpenAI {};
Also.chat.completions.create();
function createClient() { return new OpenAI(); }
const alias = createClient;
alias.chat.completions.create();
function* generated() { const yielded = yield; yielded.chat.completions.create(); }
const { ...extra } = client.responses.output;
void extra;
function send({ completions: param = null } = client.chat) { void param; }
for (const { ...page } of []) { page.chat.completions.create(); }
