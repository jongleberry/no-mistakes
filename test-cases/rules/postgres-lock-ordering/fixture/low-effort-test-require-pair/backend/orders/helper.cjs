const { createExecutor } = require('@example/db');

const db = createExecutor();

module.exports = { ready: () => db.query('SELECT 1') };
