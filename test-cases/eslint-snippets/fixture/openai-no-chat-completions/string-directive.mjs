import OpenAI from "openai";

const client = new OpenAI();
const text = "no-mistakes-disable-file openai-no-chat-completions";
client.chat.completions.create({});
void text;
