require("openai").chat.completions.create({});
require("@anthropic-ai/sdk").chat.completions.create({});
const name = "openai";
require(name).chat.completions.create({});

function shadowed() {
  function require() {
    return { chat: { completions: { create() {} } } };
  }
  require("openai").chat.completions.create({});
}
