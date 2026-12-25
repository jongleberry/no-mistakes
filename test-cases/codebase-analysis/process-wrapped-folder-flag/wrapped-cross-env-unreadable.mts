import { execSync } from "node:child_process";

declare const dir: string;
execSync(`cross-env A=1 pnpm -C ${dir} exec node server.mjs`);
