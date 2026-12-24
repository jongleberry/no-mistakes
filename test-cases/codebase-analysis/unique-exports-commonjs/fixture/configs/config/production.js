module.exports = {
  port: 80,
  databaseUrl: process.env.DATABASE_URL,
  database: { host: 'db', retries: 3 },
};
