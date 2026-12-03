import { client, make } from "./client.mjs";
import clients from "./client.mjs";
import { client as subpathClient } from "#sdk-client";
import * as remote from "./client.mjs";
import ClientList from "./clients.mjs";

client.chat.completions.create();
subpathClient.chat.completions.create();
make().chat.completions.create();
clients.make().chat.completions.create();
const makeFromDefault = clients.make;
makeFromDefault().chat.completions.create();

const required = require("./client.mjs");
required.chat.completions.create();
const imported = await import("./client.mjs");
imported.chat.completions.create();

export function select(key) {
  const selected = clients[key];
  selected.chat.completions.create();
  const { [key]: { chat: { completions } } } = remote;
  completions.create({});
}

for (const { chat: { completions } } of new ClientList()) {
  completions.create();
}

const { client: fromDefault } = clients;
fromDefault.chat.completions.create({});

for (const yielded of clients) {
  yielded.chat.completions.create({});
}

import { clients as namedClients } from "./clients.mjs";

const { client: fromNamed } = namedClients;
fromNamed.chat.completions.create({});

const defaultAlias = clients;
const { client: fromAlias } = defaultAlias;
fromAlias.chat.completions.create({});

import { loadClients } from "./clients.mjs";

for (const yielded of loadClients()) {
  yielded.chat.completions.create({});
}

const clientList = namedClients;
const makeList = loadClients;
for (const yielded of clientList) {
  yielded.chat.completions.create({});
}
for (const yielded of makeList()) {
  yielded.chat.completions.create({});
}
