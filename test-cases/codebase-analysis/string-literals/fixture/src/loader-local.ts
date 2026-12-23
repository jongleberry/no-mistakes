import { createRequire } from "./own-registry";

const require = createRequire("registry.name");
export const loaded = require("registry.lookup");
