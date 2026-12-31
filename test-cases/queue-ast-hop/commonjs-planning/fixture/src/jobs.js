const { Queue: MailQueue } = require("bullmq");
exports.mail = new MailQueue("mail");
