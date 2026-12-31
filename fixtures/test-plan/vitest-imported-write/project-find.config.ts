import { useFind } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useFind(items);
export default { test: { projects: items } };
