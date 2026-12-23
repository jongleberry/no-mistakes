const { sql } = require("@example/db");

// CommonJS allows a return at the top level of a module.
if (!process.env.DATABASE_URL) return;

module.exports = sql`SELECT id FROM items`;
