import sql from "sql-template-strings";
import { query } from "@example/db";
import { rowLock, reserve } from "./shifted-fragments.mts";

const firstLock = sql`SELECT id FROM jobs`;
firstLock.append(rowLock);
void query(firstLock);

const secondLock = sql`SELECT id FROM jobs WHERE id > 1`;
secondLock.append(rowLock);
void query(secondLock);

const firstHelper = sql`/* a */ `;
firstHelper.append(reserve);
void query(firstHelper);

const secondHelper = sql`/* a longer header */ `;
secondHelper.append(reserve);
void query(secondHelper);
