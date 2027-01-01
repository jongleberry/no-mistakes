import { buildAlias } from "./named-export";
const include = ["base.test.ts"];
const alias = buildAlias(include);
export default { resolve: { alias }, test: { include } };
