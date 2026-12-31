import { useIterate } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useIterate(items);
export default { test: { projects: items } };
