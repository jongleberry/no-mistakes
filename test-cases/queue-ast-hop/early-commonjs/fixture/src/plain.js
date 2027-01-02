const clock = require("./clock");
function schedulePlain() {
  const calendar = clock();
  calendar.upsertJobScheduler("daily", {}, { name: "send" });
}
