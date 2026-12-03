import { client } from "./client.mjs";
import clients from "./client.mjs";
import { client as subpathClient } from "#sdk-client";

client.chat.completions.create();
subpathClient.chat.completions.create();

export function select(key) {
  const selected = clients[key];
  selected.chat.completions.create();
}
