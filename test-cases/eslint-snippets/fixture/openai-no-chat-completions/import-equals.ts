import OpenAI = require("openai");

const client = new OpenAI();
client.chat.completions.create({});
(client as OpenAI).chat.completions.create({});
client!.chat.completions.create({});
