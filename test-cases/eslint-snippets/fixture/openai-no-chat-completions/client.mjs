import OpenAI from "openai";

const client = new OpenAI();
await client.chat.completions.create({ model: "gpt-4.1", messages: [] });
const draft = client.chat.completions;
const SDK = OpenAI;
const viaAlias = new SDK();
await viaAlias?.chat?.completions?.create({});
const flag = true;
const either = flag ? new OpenAI() : new SDK();
either.chat.completions.create({});
const called = OpenAI();
called.chat.completions.create({});
