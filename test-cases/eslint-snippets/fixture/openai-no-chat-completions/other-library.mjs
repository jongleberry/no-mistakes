import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic();
client.chat.completions.create();
const flag = false;
const either = flag ? new Anthropic() : { chat: { completions: { create() {} } } };
either.chat.completions.create();

const [{ chat: { completions: memberFromExt } }] = new Anthropic().clients;
memberFromExt.create({});
const extBox = { clients: new Anthropic() };
const [{ chat: { completions: fromExtBox } }] = extBox.clients;
fromExtBox.create({});
