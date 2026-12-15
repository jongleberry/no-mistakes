import * as presets from "./presets/index.mts";
export default { test: { projects: [{ test: { name: "actual" }, ...presets.project }] } };
