import plugin from "../src/index.js";
import pluginRequire = require("../src/index.js");

export const rule = plugin.rules["postgres-no-executor-adapter"];
export const commonJsRule = pluginRequire.rules["postgres-no-executor-adapter"];
export const pluginConfigs = [plugin.configs.recommended, plugin.configs.strict];
export const commonJsConfigs = [pluginRequire.configs.recommended, pluginRequire.configs.strict];
