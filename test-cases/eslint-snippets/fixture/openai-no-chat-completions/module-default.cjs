const OpenAI = require("openai");
const { client = new OpenAI() } = require("./overrides.cjs");
client.chat.completions.create({});

const { ChatClient = OpenAI } = require("node:os");
new ChatClient().chat.completions.create({});

const { client: local } = require("./overrides.cjs");
local.chat.completions.create({});

const settings = require("./settings.cjs");
const { client: { chat: { completions: fromSettings } } = new OpenAI() } = settings;
fromSettings.create({});

const { wrapper: { client: { chat: { completions: fromWrapper } } = new OpenAI() } } = settings;
fromWrapper.create({});

const { client: { chat: { completions: absent } } = new OpenAI() } = {};
absent.create({});

const { client: { chat: { completions: remote } } } = settings;
remote.create({});
