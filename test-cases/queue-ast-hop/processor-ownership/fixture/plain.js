function handler(job) { if (job.name === "sync") return 1; }
function configure(handler) { handler.default = other; }
handler.default = handler;
handler.label = "plain";
module.exports = handler;
