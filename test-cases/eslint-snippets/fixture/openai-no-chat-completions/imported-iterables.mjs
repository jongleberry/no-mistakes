import clients from "./clients.js";
import loadClients, { getConstructor } from "./factories.js";

for (const { chat: { completions } } of clients) {}
for (const { chat: { completions } } of loadClients()) {}

const Client = getConstructor();
new Client().chat.completions.create();

function readLocalFactory(loadLocal) {
  for (const { chat: { completions } } of loadLocal()) {}
}

import * as remoteClients from "./client-module.js";
function readFallback(fallback) {
  const { client = fallback } = remoteClients;
  client.chat.completions.create();
}
