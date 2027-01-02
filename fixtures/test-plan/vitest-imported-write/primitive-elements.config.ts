import { inspectMixed } from "./elements";
const test = { include: ["base.test.ts"], tag: ["x", 1, true, null] };
const result = inspectMixed(test.tag);
export default { test };
