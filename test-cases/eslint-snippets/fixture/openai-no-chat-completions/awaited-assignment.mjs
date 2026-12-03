import OpenAI from "openai";

let saved;
const clients = await (saved = [new OpenAI()]);
clients[0].chat.completions.create({});

let local;
const otherClients = await (local = [{ chat: { completions: { create() {} } } }]);
otherClients[0].chat.completions.create({});
export { saved, local };
