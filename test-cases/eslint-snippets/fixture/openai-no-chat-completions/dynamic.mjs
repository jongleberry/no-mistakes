import OpenAI from "openai";

const client = new OpenAI();
let key = "completions";
key = "other";
client.chat[key].create({});
client.chat[unknownName].create({});

function run(chat, method) {
  chat.completions[method]();
}
