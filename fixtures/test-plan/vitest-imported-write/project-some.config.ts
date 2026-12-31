import { useSome } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useSome(items);
export default { test: { projects: items } };
