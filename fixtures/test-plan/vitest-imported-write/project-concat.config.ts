import { useConcat } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useConcat(items);
export default { test: { projects: items } };
