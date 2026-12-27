import { runCursor } from "@db/cursors";
import { sql as tag } from "@example/db";
runCursor(tag.unsafe`SELECT 1`);
runCursor(tag.other`SELECT 1`);
function shadow(tag) {
  runCursor(tag.unsafe`SELECT 1`);
}
tag["tools"].unsafe = () => "/* safe */ SELECT 1";
runCursor(tag.tools.unsafe`SELECT 1`);
tag.replaced = () => "/* safe */ SELECT 1";
runCursor(tag.replaced`SELECT 1`);
const alias = tag;
const indirect = alias;
runCursor(indirect.replaced`SELECT 1`);
indirect.changed = () => "/* safe */ SELECT 1";
runCursor(tag.changed`SELECT 1`);
const tools = tag.extra;
tools.unsafe = () => "/* safe */ SELECT 1";
runCursor(tag.extra.unsafe`SELECT 1`);
