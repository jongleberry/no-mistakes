export const insertItem = `INSERT INTO items (id) VALUES ($1)`;
export const docs = "DELETE FROM items";
const quoted = "UPDATE inventory SET count = 0";
export { quoted as resetInventory };
export const removeRows = `DELETE FROM ${table}`;
const privateQuery = "DELETE FROM hidden";
export let mutable = "DELETE FROM mutable_table";
export function sample() {
  return "SELECT * FROM examples";
}
export const alias = docs;
export { docs as exampleText };
