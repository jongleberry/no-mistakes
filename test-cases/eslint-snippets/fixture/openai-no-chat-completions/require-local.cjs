const client = require("./client.cjs");
client.chat.completions.create({});

for (const { chat: { completions } } of require("./clients.cjs")) {
  completions.create({});
}
const [{ chat: { completions } }] = require("./clients.cjs");
completions.create({});
