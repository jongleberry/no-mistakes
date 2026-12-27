import { query, sql as tag } from "pg";
query(tag.unsafe`SELECT 1`);
query(tag.other`SELECT 1`);
function shadow(tag: any) {
  query(tag.unsafe`SELECT 1`);
}
