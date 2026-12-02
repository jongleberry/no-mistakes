import { query } from "@example/db";
import { helper, lock } from "./body.mts";

void query(`${lock}`, [3]);
void query(`${helper}`);
