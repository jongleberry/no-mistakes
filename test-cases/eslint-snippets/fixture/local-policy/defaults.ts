import { loom } from "weaving";
const { tool = loom } = { tool: () => {} };
tool();
const [a = loom] = [() => {}];
a();
const { missing = loom } = {};
missing();
const [empty = loom] = [undefined];
empty();
const [fn = loom, cls = loom, obj = loom, arr = loom, instance = loom, str = loom] =
  [function () {}, class {}, {}, [], new Map(), `thread`];
fn();
cls();
obj();
arr();
instance();
str();
