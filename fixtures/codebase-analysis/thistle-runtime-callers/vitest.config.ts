export default { test: { projects: [
  { resolve: { alias: { "@app": "./job.ts" } }, test: { name: "local", include: ["namespace.test.ts"] } },
  { test: { name: "worker", include: ["worker.test.ts"] } }
] } };
