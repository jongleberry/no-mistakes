import { sql as tag } from "@example/sql";
const { tools } = tag;
tools.unsafe = () => 42;
export const fragment = tag.tools.unsafe`SELECT 1`;
