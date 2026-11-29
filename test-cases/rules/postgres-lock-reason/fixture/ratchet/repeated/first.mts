import { query } from "@example/db";
import { helper, lock } from "./body.mts";

void query(`${lock}`, [1]);
void query(`${lock}`, [2]);
void query(`${helper}`);
