exports.day = (date) => require("dayjs")(date).format("YYYY-MM-DD");
exports.text = (file) => require("node:fs").readFileSync(file, "utf8");
