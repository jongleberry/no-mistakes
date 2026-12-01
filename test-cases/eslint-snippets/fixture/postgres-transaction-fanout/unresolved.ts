import { withTransaction } from "@example/db";
import { withTransaction as localTransaction } from "./db";
import * as localDb from "./db";
import { withTransaction as otherTransaction } from "@another/db";

declare const moduleName: string;
const db = require(moduleName);
const { withTransaction: named } = db;

db.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
named(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
localTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
localDb.withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));
otherTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

declare const replacement: typeof withTransaction;
withTransaction = replacement;
withTransaction(({ query }) => Promise.all([query("SELECT 1"), query("SELECT 2")]));

db.withTransaction(({ query }) => Promise.all([query("SELECT 1"), 2]));
