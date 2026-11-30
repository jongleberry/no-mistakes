import OpenAI from "openai";

function createClient() {
  return new OpenAI();
}

const client = await createClient();
client.chat.completions.create({});
createClient().chat.completions.create({});
const arrow = () => new OpenAI();
arrow().chat.completions.create({});
