module.exports = {
  port: 3000,
  databaseUrl: process.env.DEV_DATABASE_URL,
  database: { host: 'localhost', retries: -1 },
};
