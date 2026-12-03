import OpenAI from "openai";
import Anthropic from "@anthropic-ai/sdk";

const flag = true;
const client = flag ? new OpenAI() : new Anthropic();
client.chat.completions.create({});
const same = flag ? new OpenAI() : new OpenAI();
same.chat.completions.create({});
const backup = new OpenAI() ?? new Anthropic();
backup.chat.completions.create({});
const eitherSdk = new OpenAI() || new OpenAI();
eitherSdk.chat.completions.create({});

const local = { chat: { completions: { create() {} } } };
(local ?? new OpenAI()).chat.completions.create({});
(undefined ?? new OpenAI()).chat.completions.create({});
(null ?? new OpenAI()).chat.completions.create({});
export function fallBack(maybe) {
  (maybe ?? new OpenAI()).chat.completions.create({});
}
