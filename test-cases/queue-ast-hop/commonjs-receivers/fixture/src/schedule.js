const { mail } = require("./jobs");
mail.upsertJobScheduler("daily", { every: 1000 }, { name: "daily", data: {} });
