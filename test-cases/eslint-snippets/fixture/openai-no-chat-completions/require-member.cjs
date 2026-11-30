const client = require("openai");
const chat = client.chat;
chat.completions.create({});

const { completions } = require("@anthropic-ai/sdk");
completions.create({});
