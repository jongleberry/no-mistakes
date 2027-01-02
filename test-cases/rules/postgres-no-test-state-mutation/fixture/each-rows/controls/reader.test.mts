import { describe, it } from "vitest";
import { shadow } from "./shadow.mts";
import { alias } from "./alias.mts";
import { write } from "./write.mts";
import { choose } from "./choose.mts";
import { optional } from "./optional.mts";
import { escape } from "./escape.mts";
import { filtering } from "./filtering.mts";
import { replaced } from "./replaced.mts";
import { missing } from "./missing.mts";

function run(it) { it.each(shadow)("x", ({ key }) => key); }
const ref = alias; it.each(ref)("x", ({ key }) => key);
write[0].rel = input; it.each(write)("x", ({ key }) => key);
it.each(flag ? choose : [])("x", ({ key }) => key);
it.each?.(optional)("x", ({ key }) => key);
it.each(escape)("x", row => save(row));
it.each(filtering.filter(row => save(row)))("x", ({ key }) => key);
describe.each = fake; describe.each(replaced)("x", ({ key }) => key);
it.each(missing)("x", ({ key }) => key);
