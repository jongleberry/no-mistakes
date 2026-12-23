const NAME = "string-tools";
const tools = require(NAME);

export const padded = tools.pad("7");
export const { pad } = require("string-" + "tools");
