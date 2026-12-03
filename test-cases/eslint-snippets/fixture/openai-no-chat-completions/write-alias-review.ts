import OpenAI from "openai";

const localClient = { chat: { completions: { create() {} } } };
const box = { client: localClient };
box[0] = 42;
box.client.chat.completions.create();

const holder = { client: {} };
const alias = holder as any;
alias.client = new OpenAI();
holder.client.chat.completions.create();

const clients = [localClient];
clients.push(new OpenAI());
for (const { chat: { completions } } of clients) {
  completions.create();
}

const poppedClients = [localClient];
const poppedAlias = poppedClients;
poppedAlias.pop();
const [{ chat: { completions: poppedDefault } } = new OpenAI()] = poppedClients;
poppedDefault.create();
