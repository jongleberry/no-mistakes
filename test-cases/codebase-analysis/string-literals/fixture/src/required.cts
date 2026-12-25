import fs = require("node:fs");
const path = require("node:path");
const optional = require?.(`node:os`);
const wrapped = require("node:url" as const)!;
export = [fs, path, optional, wrapped, "kept export assignment"];
