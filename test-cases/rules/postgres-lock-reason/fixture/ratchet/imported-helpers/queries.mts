import { query } from "@example/db";
import defaultQuery, { first, second } from "./body.mts";

void query(`${first}`);
void query(`${first}`);
void query(`${second}`);
void query(`${defaultQuery}`);
