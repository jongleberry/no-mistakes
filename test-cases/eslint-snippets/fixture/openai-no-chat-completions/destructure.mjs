import OpenAI from "openai";

const client = new OpenAI();
const { completions } = client.chat;
const { create } = client.chat.completions;
const {
  chat: { completions: nested },
} = client;
({ completions: assigned } = client.chat);
function send({ completions: param } = client.chat) {}
const { "completions": quoted } = client.chat;
