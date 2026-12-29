import { readPool, query, connect, type Client } from "db";
readPool("SELECT id FROM uploads WHERE batch_id = 1");
query("SELECT id FROM uploads WHERE batch_id = 2");
const client = connect();
client.query("SELECT id FROM uploads WHERE batch_id = 3");
function load(tx: Client) {
  return tx.query("SELECT id FROM uploads WHERE batch_id = 4");
}
