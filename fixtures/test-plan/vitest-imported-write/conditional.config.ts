import { extend } from "./helper";
const shared = ["base.test.ts"];
const other = ["base.test.ts"];
const _count = extend(process.env.CI ? shared : other);
export default { test: { include: shared } };
