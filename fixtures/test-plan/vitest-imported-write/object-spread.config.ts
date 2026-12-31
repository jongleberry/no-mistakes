import { replaceList } from "./helper";
const base = { include: ["base.test.ts"] };
replaceList(base);
export default { test: { ...base } };
