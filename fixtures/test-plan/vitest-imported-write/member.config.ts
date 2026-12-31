import add from "./helper";
const config = { test: { include: ["base.test.ts"] } };
const count = add(config.test);
export default config;
