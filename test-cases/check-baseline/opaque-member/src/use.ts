import { sql } from "./values";
client.query({ ...options });
client.query(config.sql);
client.query(sql + suffix);
const combined = sql + suffix;
client.query(combined);
client.query(builders.statement());
