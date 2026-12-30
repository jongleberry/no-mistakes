import { $ } from "./shell"; await $`bun run task.ts`;
import { other } from "./shell"; other`bun run unrelated.ts`;
