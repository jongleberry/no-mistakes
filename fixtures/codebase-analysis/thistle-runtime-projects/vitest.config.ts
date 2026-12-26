export default { test: { projects: [
  { resolve: { alias: { "@thistle/sprig": "./packages/sprig/src/index.ts" } }, test: { name: "remap", include: ["meadow.test.ts"] } },
  { test: { name: "ordinary", include: ["other.test.ts"] } }
] } };
