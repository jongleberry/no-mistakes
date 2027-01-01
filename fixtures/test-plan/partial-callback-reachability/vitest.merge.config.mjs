import { mergeConfig } from "vitest/config";
export default () => { console.log("start"); const c = { test: { include: ["known/**/*.test.js"], setupFiles: ["./test/setup.ts"] } }; return mergeConfig({}, c); };
