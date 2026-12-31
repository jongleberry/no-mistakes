import add from "./helper";
const config = { test: { include: ["base.test.ts"] } };
const _count = add(config.test);
export default config;
