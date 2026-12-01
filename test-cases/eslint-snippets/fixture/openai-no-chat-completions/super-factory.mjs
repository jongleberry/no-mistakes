import OpenAI from "openai";

function Base() {
  return new OpenAI();
}

class Client extends Base {}

new Client().chat.completions.create({});

function Local() {
  return {};
}

class Plain extends Local {}

new Plain().chat.completions.create({});

function Mixed(flag) {
  if (flag) return new OpenAI();
  return {};
}

class MixedClient extends Mixed {}

new MixedClient().chat.completions.create({});

class Inline extends (function InlineBase() {
  return new OpenAI();
}) {}

new Inline().chat.completions.create({});
