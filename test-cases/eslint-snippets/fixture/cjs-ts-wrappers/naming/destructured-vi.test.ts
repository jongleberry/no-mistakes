const moduleName = "vitest";
const sdk = require(moduleName);
const { vi: renamed } = sdk;
renamed.mock("react");
