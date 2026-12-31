import { inspectMixed } from "./elements";
const include = ["base.test.ts"];
const items = ["first", include];
const result = inspectMixed(items);
export default { test: { include } };
