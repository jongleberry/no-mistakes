import { defineConfig } from "vitest/config";

let retry = 0;
let test = { retry };

export default defineConfig({ test });
