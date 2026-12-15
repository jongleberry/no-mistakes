client.query();
client.query({ ...opts, text: "SELECT 1" });
client.query({ [key]: "SELECT 1" });
client.query({ text() {}, other: 1 });
client.query({ text: "SELECT 1", text: "SELECT 2", other: 1 });
client.query({ other: 1, text: "SELECT 1" });
client.query({ ["text"]: "SELECT 3" });
client.query({ text: "SELECT 4", [key]: "override" });
client.query({ text: "SELECT 5", ...opts });
