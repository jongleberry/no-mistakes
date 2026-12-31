import { useElement } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useElement(items);
export default { test: { projects: items } };
