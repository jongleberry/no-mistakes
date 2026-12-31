import { inspectMixed } from "./elements";
const test = { include: ["base.test.ts"], tag: [/synthetic/] };
const result = inspectMixed(test.tag);
export default { test };
