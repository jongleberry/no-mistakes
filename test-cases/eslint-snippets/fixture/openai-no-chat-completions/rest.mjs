import OpenAI from "openai";

const client = new OpenAI();
const { ...rest } = client.chat;
const { ...whole } = client;
whole.chat.completions.create();
const transcript = { chat: { completions: { create() {} } } };
const { ...copied } = transcript;
copied.chat.completions.create();
