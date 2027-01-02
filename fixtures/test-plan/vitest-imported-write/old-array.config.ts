import { replace } from "./helper";
import { writeBase } from "./uses";
const include = ["base.test.ts"];
const config = { test: { include } };
replace(config);
writeBase(include);
export default config;
