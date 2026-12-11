import { readdirSync } from "node:fs";

// no-mistakes-disable-next-line test-no-live-repository-scan -- shipped migration inputs
readdirSync(new URL("./assets/migrations", import.meta.url));
