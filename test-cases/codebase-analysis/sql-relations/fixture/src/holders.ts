import client from "@example/db";
import { pool } from "@example/db";
import other from "other-package";

export const fromDefault = client.sql`SELECT 1 FROM default_holder`;
export const fromExport = pool.sql`SELECT 1 FROM export_holder`;
export const unrelatedMember = pool.text`SELECT 1 FROM other_member`;
export const unrelatedModule = other.sql`SELECT 1 FROM other_module`;
