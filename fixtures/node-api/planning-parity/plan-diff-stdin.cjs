const { testsPlan } = require("../../../packages/no-mistakes/index.js");

async function run() {
  const root = process.argv[2];
  const plan = await testsPlan({ root, framework: "vitest", diffStdin: true });
  process.stdout.write(JSON.stringify(plan));
}

run().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
