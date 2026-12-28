async function route(job) { if (job.name === "sync") return 1; }
module.exports = route;
