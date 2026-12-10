const { mkdtempSync, readdirSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const process = require("node:process");

const root = mkdtempSync(join(tmpdir(), "scan-"));
process["cwd"] = () => root;
readdirSync(process.cwd());
