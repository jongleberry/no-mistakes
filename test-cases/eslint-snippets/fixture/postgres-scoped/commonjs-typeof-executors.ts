const { read: readAccount } = require("@example/db");
const { read: unrelatedRead } = require("@example/other");
let { read: mutableRead } = require("@example/db");

function load(deps: { exec: typeof readAccount }, exec: typeof readAccount) {
  deps.exec("COMMIT");
  exec("ROLLBACK");
}

function unrelated(deps: { exec: typeof unrelatedRead }, exec: typeof mutableRead) {
  deps.exec("COMMIT");
  exec("ROLLBACK");
}
