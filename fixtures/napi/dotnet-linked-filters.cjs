"use strict";

const api = require("../../packages/no-mistakes/index.js");

async function main() {
  const batched = await api.analyzeProject({
    root: process.argv[2],
    reports: [
      {
        type: "testsPlan",
        framework: "dotnet",
        environment: "all",
        changedFiles: ["managed/East.cs", "managed/North.cs"],
      },
    ],
  });
  process.stdout.write(JSON.stringify(batched.reports[0].result));
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
