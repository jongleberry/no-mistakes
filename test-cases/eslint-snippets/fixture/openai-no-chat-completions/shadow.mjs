import OpenAI from "openai";

new OpenAI().chat.completions.create({});

function wrapper() {
  function OpenAI() {
    return { chat: { completions: { create() {} } } };
  }
  return new OpenAI().chat.completions.create({});
}
