import { query, sql as tag } from "@example/db";
query(tag.unsafe`BEGIN`);
query(tag.other`COMMIT`);
function shadow(tag: any) {
  query(tag.unsafe`COMMIT`);
}
