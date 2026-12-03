import OpenAI from "openai";

const client = new OpenAI();
function run(receiver, input) {
  client.chat.completions.create.bind(receiver)(input);
}

function forward(client, receiver, input) {
  client.chat.completions.create.bind(receiver)(input);
}
