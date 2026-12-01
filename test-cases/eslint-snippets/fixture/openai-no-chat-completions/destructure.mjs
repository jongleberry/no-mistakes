import OpenAI from "openai";

const client = new OpenAI();
const { completions } = client.chat;
const { create } = client.chat.completions;
const {
  chat: { completions: nested },
} = client;
({ completions: assigned } = client.chat);
function send({ completions: param } = client.chat) {}
const { 1n: skipped, "completions": quoted } = client.chat;

const {
  client: {
    chat: { completions: fromHolder },
  },
} = { client: new OpenAI() };
fromHolder.create({});

const {
  client: {
    chat: { completions: localNested },
  },
} = { client: { chat: { completions: { create() {} } } } };
localNested.create();

function hidden(extra) {
  const {
    client: {
      chat: { completions: hiddenCompletions },
    },
  } = { client: {}, ...extra };
  return hiddenCompletions;
}

const {
  absent: {
    chat: { completions: absentCompletions },
  },
} = { client: new OpenAI() };
void absentCompletions;

const {
  chat: {
    completions: { create: nestedCreate },
  },
} = client;
void nestedCreate;

const {
  0: {
    chat: { completions: indexed },
  },
} = { 0: new OpenAI() };
indexed.create({});
