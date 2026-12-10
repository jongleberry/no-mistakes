import { readdirSync } from "node:fs";

// no-mistakes-disable-next-line test-no-live-repository-scan -- shipped migration inputs
readdirSync("assets/migrations");
