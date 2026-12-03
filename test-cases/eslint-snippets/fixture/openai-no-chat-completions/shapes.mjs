import OpenAI from "openai";

const client = new OpenAI();
let counter = 0;
const flag = true;
const updated = ++counter;
updated.chat.completions.create();
const added = 1 + 2;
added.chat.completions.create();
const negated = !flag;
negated.chat.completions.create();
const listed = [];
listed.chat.completions.create();
const label = `client`;
label.chat.completions.create();
const value = {};
new value().chat.completions.create();
new missing().chat.completions.create();
client.chat().completions.create();
class Holder {
  #chat = null;
  run() {
    return this.#chat.completions.create();
  }
}
client[true].chat.completions.create();
client[1].completions.create();
(client, client).chat.completions.create();
(client).chat.completions.create();
const bound = (boundAlias = new OpenAI());
bound.chat.completions.create();
const either = new OpenAI() || new OpenAI();
either.chat.completions.create();
const maybe = flag && new OpenAI();
maybe.chat.completions.create();
const left = right;
const right = left;
left.chat.completions.create();
var shared = new OpenAI();
var shared = {};
shared.chat.completions.create();
try {
  client.responses.create({});
} catch (caught) {
  caught.chat.completions.create();
}
function first() {
  return second();
}
function second() {
  return first();
}
first().chat.completions.create();
client.chat += 1;
for (const { completions } of []) {
}
class Client extends OpenAI {}
Client().chat.completions.create();
function* generated() {
  const yielded = yield new OpenAI();
  yielded.chat.completions.create();
  (yield new OpenAI()).chat.completions.create();
}
const dyn = globalThis.key;
const { [dyn]: taken } = client.chat;
void taken;
