const path = require("node:path");
const { installNativeApiLockTrace } = require("../../../../tests/js/native-api-lock-trace.js");

const addonPath = path.join(__dirname, "cpu-addon.cjs");
installNativeApiLockTrace({ addonPath, logPath: process.argv[2] });
require(addonPath).checkJson("{}");
