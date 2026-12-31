import { readTag } from "./elements";
const test = { include: ["base.test.ts"], tag: /synthetic/ };
const result = readTag(test);
export default { test };
