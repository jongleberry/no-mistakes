import { inspectWithLabel } from "./helper";
const label = "unit";
const include = ["base.test.ts"];
const _result = inspectWithLabel(include, label);
export default { test: { include } };
