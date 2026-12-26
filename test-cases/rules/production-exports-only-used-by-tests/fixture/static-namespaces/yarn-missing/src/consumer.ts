import * as loom from "./loom";
const shade: loom.Yarn = "blue";
const tool: loom.Shuttle = { shade };
const missing: loom.Spindle = tool;
loom.weave(tool);
