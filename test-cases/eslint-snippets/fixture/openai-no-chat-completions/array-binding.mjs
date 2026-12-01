import OpenAI from "openai";

const [
  {
    chat: { completions },
  },
] = [new OpenAI()];
completions.create({});

const [
  {
    chat: { completions: local },
  },
] = [{ chat: { completions: { create() {} } } }];
local.create();

function use({
  clients: [{ chat: { completions: nested } }],
}) {
  return nested.create({});
}

const [kept, , ...rest] = [new OpenAI()];
void kept;
void rest;

const [...[{ chat: { completions: fromRest } }]] = [new OpenAI()];
fromRest.create({});

const [...{ chat: { completions: fromObjectRest } }] = [new OpenAI()];
void fromObjectRest;

const { clients: [{ chat: { completions: fromClients } }] } = { clients: [new OpenAI()] };
fromClients.create({});

const { clients: [{ chat: { completions: fromLocalClients } }] } = {
  clients: [{ chat: { completions: { create() {} } } }],
};
void fromLocalClients;

const { client: [{ chat: { completions: fromKnown } }] } = { client: new OpenAI() };
void fromKnown;

const { rows: [[{ chat: { completions: innerRow } }]] } = { rows: [new OpenAI()] };
void innerRow;

const { client: [{ chat: { completions: fromLocal } }] } = {
  client: { chat: { completions: { create() {} } } },
};
void fromLocal;
