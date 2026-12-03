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

const sequenceClients = [localClient];
const sequenceAlias = (0, sequenceClients);
sequenceAlias.pop();
const [{ chat: { completions: sequenceDefault } } = new OpenAI()] = sequenceClients;
sequenceDefault.create();

const untouchedClients = [localClient];
const unrelated = (untouchedClients, []);
unrelated.pop();
const [{ chat: { completions: untouchedDefault } } = new OpenAI()] = untouchedClients;
untouchedDefault.create();

const wrapped = { inner: { client: {} }, sibling: { client: localClient } };
const { inner } = wrapped;
inner.client = new OpenAI();
wrapped.inner.client.chat.completions.create({});
wrapped.sibling.client.chat.completions.create({});

export function unknownAlias(key: "a") {
  const dynamic = { a: { client: localClient } };
  const { [key]: alias } = dynamic;
  alias.client = new OpenAI();
  dynamic.a.client.chat.completions.create({});
}

export function unchangedAlias(key: "a") {
  const dynamic = { a: { client: localClient } };
  const { [key]: alias } = dynamic;
  void alias;
  dynamic.a.client.chat.completions.create({});
}
