import { destructure } from "./uses";
const include = ["base.test.ts"];
destructure(include);
export default { test: { include } };
