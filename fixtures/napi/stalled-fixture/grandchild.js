// Never exits on its own; survival past teardown proves group killing failed.
// Writes its pid so the test can probe whether teardown really killed it.
const { renameSync, writeFileSync } = require("node:fs");

if (process.env.STALLED_IGNORE_SIGTERM === "1") process.on("SIGTERM", () => {});
const pidFile = process.argv[2];
const temporaryPidFile = `${pidFile}.${process.pid}.tmp`;
writeFileSync(temporaryPidFile, String(process.pid));
renameSync(temporaryPidFile, pidFile);
setInterval(() => {}, 60_000);
