import { defineConfig } from "vitest/config";

let retry = 2;
let test = { retry };

export default defineConfig({ test });
