import { execute } from "@example/db";
import { from } from "pg-copy-streams";

declare const statement: string;
execute(from(statement));
