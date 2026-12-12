// A fixture that forks a grandchild and then stalls forever without emitting
// either an IPC message or an exit event, exercising teardown deadlines.
const { fork } = require("node:child_process");
const { join } = require("node:path");

fork(join(__dirname, "grandchild.js"), [process.env.STALLED_PID_FILE], {
  stdio: ["ignore", "ignore", "inherit", "ipc"],
});
setInterval(() => {}, 60_000);
