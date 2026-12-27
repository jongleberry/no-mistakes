import { runCursor } from "@db/cursors";
import { sql as tag } from "@example/db";
runCursor(tag.unsafe`SELECT 1`);
runCursor(tag.other`SELECT 1`);
function shadow(tag) {
  runCursor(tag.unsafe`SELECT 1`);
}
