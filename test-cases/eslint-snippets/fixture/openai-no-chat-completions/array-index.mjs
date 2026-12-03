import OpenAI from "openai";

const clients = [new OpenAI(), { chat: { completions: { create() {} } } }];
clients[0].chat.completions.create();
clients[1].chat.completions.create();
clients["00"]?.chat.completions.create();

const first = 0;
const alias = clients;
alias[first].chat.completions.create();
const chat = clients["0"].chat;
chat.completions.create();

const holder = { rows: [[new OpenAI()]] };
holder.rows[0][0].chat.completions.create();

const changed = [new OpenAI(), new OpenAI()];
changed[1] = {};
changed[0].chat.completions.create();
changed[1].chat.completions.create();

const aliasedWrite = [new OpenAI()];
const access = aliasedWrite;
access[0] = {};
access[0].chat.completions.create();

export function send(index, moreClients) {
  clients[index].chat.completions.create();
  [new OpenAI(), ...moreClients][0].chat.completions.create();
  [...moreClients, new OpenAI()][0].chat.completions.create();
}

const group = { clients: [new OpenAI(), new OpenAI()] };
group.clients[1] = {};
group.clients[0].chat.completions.create();
group.clients[1].chat.completions.create();

const original = [new OpenAI()];
const alternate = original;
delete alternate[first];
original[0]?.chat.completions.create();

const incremented = [new OpenAI()];
incremented[0]++;
incremented[0].chat.completions.create();

const sparse = [, new OpenAI()];
sparse[0]?.chat.completions.create();
sparse[1].chat.completions.create();
sparse[2]?.chat.completions.create();

const nested = [[new OpenAI(), new OpenAI()]];
nested[0][1] = {};
nested[0][0].chat.completions.create();
nested[0][1].chat.completions.create();

const truncated = [new OpenAI()];
truncated.length = 0;
truncated[0]?.chat.completions.create();

const forInTarget = [new OpenAI()];
for (forInTarget[0] in { k: 1 }) {
  // mark slot written via for-in target
}
forInTarget[0].chat.completions.create();

const sharedRow = [new OpenAI()];
const outerRows = [sharedRow];
outerRows[0].length = 0;
outerRows[0][0]?.chat.completions.create();

const untouchedRows = [[new OpenAI()]];
untouchedRows[0][0].chat.completions.create();

const reordered = [{ chat: { completions: { create() {} } } }, new OpenAI()];
reordered.reverse();
reordered[0].chat.completions.create();

const aliased = [new OpenAI(), {}];
const mutationAlias = aliased;
mutationAlias.reverse();
aliased[0].chat.completions.create();

const stableClients = [new OpenAI()];
let reassignedAlias = stableClients;
reassignedAlias = [];
stableClients[0].chat.completions.create();
