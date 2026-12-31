import { useEvery } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useEvery(items);
export default { test: { projects: items } };
