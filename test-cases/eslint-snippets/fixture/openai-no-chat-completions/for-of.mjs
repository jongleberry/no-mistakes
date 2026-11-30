import OpenAI from "openai";
import Anthropic from "@anthropic-ai/sdk";

function send(clients) {
  for (const { chat: { completions } } of clients) {
    completions.create({});
  }
}

const local = [{ chat: { completions: { create() {} } } }];
for (const { chat: { completions } } of local) {
  completions.create({});
}

const sdkList = [new OpenAI()];
for (const { chat: { completions } } of sdkList) {
  completions.create({});
}

const foreign = [new Anthropic()];
for (const { chat: { completions } } of foreign) {
  completions.create({});
}

const mixed = [new OpenAI(), local[0]];
for (const { chat: { completions } } of mixed) {
  completions.create({});
}
