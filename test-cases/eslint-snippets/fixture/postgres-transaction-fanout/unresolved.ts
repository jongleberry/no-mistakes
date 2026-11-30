import { withTransaction } from "@example/db";
import { withTransaction as otherTransaction } from "./db";

declare const moduleName: string;
const db = require(moduleName);
const { withTransaction: named } = db;

db.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
named(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
otherTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

declare const replacement: typeof withTransaction;
withTransaction = replacement;
withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

db.withTransaction(({ query }) => Promise.all([query("SELECT 1"), 2]));
