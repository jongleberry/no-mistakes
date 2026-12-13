import { makeBase } from "./make-base";

const base = makeBase({ use: {} });
export default { projects: [{ testDir: "browser" }], ...base };
