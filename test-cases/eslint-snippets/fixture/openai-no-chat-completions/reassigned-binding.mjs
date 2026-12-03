import OpenAI from "openai";

const client = new OpenAI();

function makeClient() {
  return {};
}
makeClient = () => new OpenAI();
makeClient().chat.completions.create({});

class Plain {}
Plain = OpenAI;
new Plain().chat.completions.create({});

let { ...rest } = {};
rest = client;
rest.chat.completions.create({});
