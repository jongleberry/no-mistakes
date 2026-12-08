import { createRequire } from "node:module";
import { readShardTestPattern } from "./native-api-shards.mts";

const require = createRequire(import.meta.url);
const base = require("../../vitest.config.js");

export default {
  ...base,
  test: {
    ...base.test,
    testNamePattern: readShardTestPattern(),
  },
};
