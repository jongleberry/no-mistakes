import { useToSorted } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useToSorted(items);
export default { test: { projects: items } };
