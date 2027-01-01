const { Queue } = require("bullmq");
const solo = new Queue("local");
module.exports = solo;
