import { createRequire } from "node:module";

const load = createRequire(import.meta.url);
const specifier = process.env.CREATED_REQUIRE_TARGET;
load(specifier);
