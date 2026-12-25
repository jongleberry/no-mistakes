const { read } = require("@example/db");

exports.fetchOne = (id) => read(id);
