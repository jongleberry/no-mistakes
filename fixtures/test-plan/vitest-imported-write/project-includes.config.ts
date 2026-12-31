import { useIncludes } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useIncludes(items);
export default { test: { projects: items } };
