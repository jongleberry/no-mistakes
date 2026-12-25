import { execSync } from "node:child_process";

execSync("cd app && sudo ./setup && node a.mjs");
execSync("cd app && { ./prepare && node b.mjs; }");
execSync("cd app && nohup ./daemon & node h.mjs");
execSync("cd app && exec /sbin/tini -- node c.mjs");
execSync("cd app && sudo /usr/bin/install -d /data && node i.mjs");
execSync("cd app && sudo mkdir -p ./data && node k.mjs");
execSync("cd app && exec ./node_modules/.bin/dotenvx run -- node server.mjs");
execSync("cd infra && sudo /usr/bin/docker compose up -d");
