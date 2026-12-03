import OpenAI from "@acme/openai";

const client = new OpenAI();
client.chat.completions.create({});

import ScopedClient from "@acme/-sdk";
new ScopedClient().chat.completions.create({});
