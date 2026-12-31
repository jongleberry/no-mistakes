import { inspectPure } from "./helper";
const include = ["base.test.ts"];
const envKey = "CI";
const _result = inspectPure(
  include,
  "unit",
  undefined,
  import.meta.dirname,
  process.env.CI,
  process.env[envKey],
);
export default { test: { include } };
