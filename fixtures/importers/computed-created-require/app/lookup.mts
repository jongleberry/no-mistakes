import { createRequire } from "node:module";

const load = createRequire(import.meta.url);
load.resolve(process.env.CREATED_REQUIRE_TARGET);
