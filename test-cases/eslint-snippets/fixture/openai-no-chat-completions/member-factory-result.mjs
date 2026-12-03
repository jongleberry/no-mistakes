import OpenAI from "openai";

const factories = {
  makeClient() {
    return new OpenAI();
  },
};
const { chat: { completions } } = factories.makeClient();
factories.makeClient().chat.completions.create();
