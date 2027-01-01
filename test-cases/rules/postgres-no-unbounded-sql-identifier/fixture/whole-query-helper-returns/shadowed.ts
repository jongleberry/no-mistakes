import { query } from "@example/db";
const process = require("./config");

query(`SELECT * FROM ${process.env.SCHEMA}.stock`);
