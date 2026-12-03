import OpenAI from "openai";

const client = new OpenAI();
client.chat().completions.create({});
client.chat.completions.create({}).then(() => {});
