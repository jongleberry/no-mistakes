import base from "../../vitest.config.js";
import { readShardTestPattern } from "./native-api-shards.mts";

export default {
  ...base,
  test: {
    ...base.test,
    testNamePattern: readShardTestPattern(),
  },
};
