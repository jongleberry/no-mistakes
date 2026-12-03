const mod = await import("openai");
const client = new mod.default();
client.chat.completions.create({});
const name = "openai";
const dynamic = await import(name);
new dynamic.default().chat.completions.create({});
const local = await import("./client.mjs");
new local.default().chat.completions.create({});
