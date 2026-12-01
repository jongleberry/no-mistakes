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
