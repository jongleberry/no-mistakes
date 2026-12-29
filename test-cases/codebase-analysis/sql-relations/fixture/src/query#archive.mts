export const statement = "SELECT * FROM archived_items";
export { insertItem as forwarded } from "./queries.mjs";
export * as queries from "./queries.mjs";
export default statement;
export const computed = statement.trim();
