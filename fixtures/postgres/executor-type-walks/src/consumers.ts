import type { Reader as Client } from "./report";
export { accounts as list } from "./report";

export function run(client: Client) {
  return client.read("SELECT id FROM entries");
}
