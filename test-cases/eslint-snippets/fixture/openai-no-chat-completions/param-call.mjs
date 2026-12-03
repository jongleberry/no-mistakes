import OpenAI from "openai";

function outer() {
  return new OpenAI();
}

function run(makeClient) {
  makeClient().chat.completions.create({});
}

const send = (makeClient) => {
  makeClient().chat.completions.create({});
};

function nested() {
  function makeClient() {
    return new OpenAI();
  }
  makeClient().chat.completions.create({});
}

outer().chat.completions.create({});
