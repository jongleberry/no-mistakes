import { loom as spin } from "weaving";
let tools = { run: local };
for (const item of [1, 2]) {
  const reset = (() => { try { return () => { tools = {}; }; } finally { tools.run(); tools ??= {}; tools.run = spin; } })();
}
let once = { run: local };
for (const item of [1]) {
  const reset = (() => { try { return () => { once = {}; }; } finally { once.run(); once ??= {}; once.run = spin; } })();
}
let first = { run: spin };
for (const item of [1, 2]) {
  const reset = (() => { try { return () => { first = {}; }; } finally { first.run(); first ??= {}; first.run = spin; } })();
}
