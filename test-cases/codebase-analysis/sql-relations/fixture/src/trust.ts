import { sql } from "@example/db";
import { sql as query } from "@example/db/pool";
import * as db from "@example/db";
import defaultTag from "sql-template-strings";
import { sql as foreign } from "other-package";
import styled from "styled-components";
import { createSql } from "./factory";

const alias = sql;
let changed = sql;
changed = foreign;
const made = createSql();
const local = (strings: TemplateStringsArray) => strings.join("");

export const named = sql`SELECT 1 FROM named_import`;
export const renamed = query`SELECT 1 FROM renamed_import`;
export const member = db.sql`SELECT 1 FROM namespace_member`;
export const byDefault = defaultTag`SELECT 1 FROM default_import`;
export const aliased = alias`SELECT 1 FROM const_alias`;
export const hoisted = () => later`SELECT 1 FROM hoisted_local`;
function later(strings: TemplateStringsArray) {
  return strings.join("");
}

export const otherPackage = foreign`SELECT 1 FROM other_package`;
export const localArrow = local`SELECT 1 FROM local_arrow`;
export const styles = styled.div`color: red;`;
export const wrapped = styled(named)`color: blue;`;
export const raw = String.raw`SELECT 1 FROM string_raw`;

export const reassigned = changed`SELECT 1 FROM reassigned`;
export const fromFactory = made`SELECT 1 FROM factory_result`;
export const global = unbound`SELECT 1 FROM unbound_tag`;
export const method = sql.raw`SELECT 1 FROM tag_member`;
export const called = sql.type("row")`SELECT 1 FROM tag_call`;
export const parameter = (sql: Tag) => sql`SELECT 1 FROM parameter_tag`;
export const destructured = ({ tag }: Tags) => tag`SELECT 1 FROM destructured_tag`;
export class Repo {
  find() {
    return this.sql`SELECT 1 FROM this_member`;
  }
}
export const inner = () => {
  function sql(strings: TemplateStringsArray) {
    return strings.join("");
  }
  return sql`SELECT 1 FROM inner_function`;
};
