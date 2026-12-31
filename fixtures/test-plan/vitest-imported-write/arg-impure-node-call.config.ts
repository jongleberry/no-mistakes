import path from "node:path";
import { inspectPure } from "./helper";
const include = ["base.test.ts"];
const _result = inspectPure(
  include,
  path.resolve(__dirname, `${include.push("added.test.ts")}`),
);
export default { test: { include } };
