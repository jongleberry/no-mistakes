import OpenAI from "openai";

const client = new OpenAI();
const chat = client.chat;
chat.completions.create({});
const method = "completions";
client.chat[method].create({});
client.chat[`completions`].create({});
