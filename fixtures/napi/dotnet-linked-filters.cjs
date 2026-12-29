"use strict";

const api = require("../../packages/no-mistakes/index.js");

async function main() {
  const changedFiles = process.argv.slice(3);
  const batched = await api.analyzeProject({
    root: process.argv[2],
    reports: [
      {
        type: "testsPlan",
        fullSuiteThreshold: "off",
        framework: "dotnet",
        environment: "all",
        changedFiles:
          changedFiles.length > 0 ? changedFiles : ["managed/East.cs", "managed/North.cs"],
      },
    ],
  });
  process.stdout.write(JSON.stringify(batched.reports[0].result));
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
