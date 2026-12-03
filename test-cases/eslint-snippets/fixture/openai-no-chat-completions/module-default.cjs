const OpenAI = require("openai");
const { client = new OpenAI() } = require("./overrides.cjs");
client.chat.completions.create({});

const { ChatClient = OpenAI } = require("node:os");
new ChatClient().chat.completions.create({});

const { client: local } = require("./overrides.cjs");
local.chat.completions.create({});
