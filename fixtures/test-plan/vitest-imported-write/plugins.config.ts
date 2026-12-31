import { makePlugins } from "./helper";
const options = { react: true, name: "unit", include: ["base.test.ts"] };
const plugins = makePlugins(options);
export default { plugins, test: options };
