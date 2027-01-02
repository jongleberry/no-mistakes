const calendar = require("./calendar-client");
function remind() {
  const client = calendar();
  client.upsertJobScheduler("weekly", {}, { name: "remind" });
}
