import { inspectPure } from "./helper";
const include = ["base.test.ts"];
const prefix = "unit";
const enabled = true;
const _result = inspectPure(
  include,
  `${prefix}-suite`,
  prefix + "/a",
  enabled && prefix,
  !enabled,
);
export default { test: { include } };
