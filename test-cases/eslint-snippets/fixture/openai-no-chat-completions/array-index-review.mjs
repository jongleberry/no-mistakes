import OpenAI from "openai";

const clients = [{}];
const alias = (0, clients);
alias[0] = new OpenAI();
clients[0].chat.completions.create();

const untouched = [new OpenAI()];
const other = (untouched, [{}]);
other[0] = {};
untouched[0].chat.completions.create();

const swapped = [{}, new OpenAI()];
(Date.now(), swapped).reverse();
swapped[0].chat.completions.create();

const computed = [{}];
const method = flag ? "fill" : "slice";
computed[method](new OpenAI());
computed[0].chat.completions.create();

const holder = { client: { chat: { completions: { create() {} } } } };
for (holder.client in {}) {}
holder.client.chat.completions.create();

const rows = [flag ? [new OpenAI()] : [{}]];
rows[0][0].chat.completions.create();

const localRows = [[{ chat: { completions: {} } }, []]];
const tail = localRows[0][1];
tail.reverse();
for (const [{ chat: { completions } }] of localRows) {}

const localComputed = [
  {
    chat: { completions: { create() {} } },
    [(Date.now(), "metadata")]: "value",
  },
];
localComputed[0].chat.completions.create();

const conditionalClients = flag ? [new OpenAI()] : [new OpenAI()];
conditionalClients[0].chat.completions.create();

const conditionalRow = flag ? [new OpenAI()] : [new OpenAI()];
const conditionalMatrix = [conditionalRow];
conditionalMatrix[0][0].chat.completions.create();

const conditionalLocal = flag ? [localComputed[0]] : [{}];
conditionalLocal[0]?.chat?.completions?.create?.();

const rewrittenConditional = flag ? [{}] : [{}];
rewrittenConditional[0] = new OpenAI();
rewrittenConditional[0].chat.completions.create();
