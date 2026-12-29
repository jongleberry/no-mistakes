function handler(job) { if (job.name === "sync") return 1; }
function other(task) { if (task.name === "import") return 2; }
handler.default = other;
module.exports = handler;
