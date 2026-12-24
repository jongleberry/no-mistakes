import { exec, execSync } from "node:child_process";

exec("pnpm -C s/decoy run build && node s/after-and.mjs");
exec("yarn --cwd s/decoy build; node s/after-semi.mjs");
exec("bun --cwd s/decoy run build | node s/after-pipe.mjs");
execSync("env -C s/decoy make || node s/after-or.mjs");
Bun.$`uv run --directory s/decoy pytest
  node s/after-newline.mjs`;
exec("env -C $DIR make && node s/after-unreadable.mjs");
exec("deno run --env-file s/q-settings.env s/deno-env-string.ts");
exec("VERSION=$(node s/sub-version.mjs --short) && node s/after-sub.mjs");
exec("VERSION=$(node s/sub-before-inline.mjs --all) && node -e 1");
Bun.$`echo $(node ${"./s/sub-value.mjs"} --flag)`;
