const OpenAI = require("openai");
const rows = require("other-library");
rows[0] = new OpenAI();
for (const { chat: { completions } } of rows) {}

const untouched = require("other-library");
for (const { chat: { completions } } of untouched) {}
