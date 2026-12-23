import { sql } from "@example/db";
import * as db from "@example/db";
import client from "@example/db";
import { pool } from "@example/db";
import * as other from "other-package";
import styled from "styled-components";
import { createSql } from "./factory";
import * as factories from "./factory";

const alias = db;
const holder = { sql };
const local = () => sql;
class Registry {
  static sql = sql;
}

export const computedNamespace = db["sql"]`SELECT 1 FROM computed_namespace`;
export const computedDefault = client["sql"]`SELECT 1 FROM computed_default`;
export const computedNamed = pool["sql"]`SELECT 1 FROM computed_named`;
export const computedKey = (key: string) => db[key]`SELECT 1 FROM computed_key`;
export const aliasedNamespace = alias.sql`SELECT 1 FROM aliased_namespace`;
export const nestedMember = db.helpers.sql`SELECT 1 FROM nested_member`;
export const afterComputed = db["sql"].raw`SELECT 1 FROM after_computed`;
export const objectHolder = holder.sql`SELECT 1 FROM object_holder`;
export const classStatic = Registry.sql`SELECT 1 FROM class_static`;
export const factory = createSql()`SELECT 1 FROM inline_factory`;
export const namespaceFactory = factories.createSql()`SELECT 1 FROM namespace_factory`;
export const localFactory = local()`SELECT 1 FROM local_factory`;
export const awaited = async () => (await import("@example/db")).sql`SELECT 1 FROM awaited`;
export const required = require("@example/db").sql`SELECT 1 FROM inline_require`;
export const constructed = new Tagger()`SELECT 1 FROM constructed`;

export const unrelated = other["sql"]`SELECT 1 FROM unrelated_computed`;
export const unrelatedMember = other.helpers.sql`SELECT 1 FROM unrelated_nested`;
export const otherExport = db["text"]`SELECT 1 FROM other_export`;
export const style = styled(Box)`color: red;`;
export const styleAttrs = styled.div.attrs({})`color: red;`;
