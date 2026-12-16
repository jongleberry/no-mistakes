import { createRequire } from "node:module";
const load = createRequire(new URL(`../other/[tenant]/entry.mjs`, import.meta.url));
load("#exact");
