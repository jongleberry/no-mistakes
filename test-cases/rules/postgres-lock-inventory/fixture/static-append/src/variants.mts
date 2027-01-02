import sql from "sql-template-strings";
export const optional = sql` FOR UPDATE`;
export const shadow = sql` FOR UPDATE`;
export const dynamic = sql` WHERE label = ${label}`;
export let mutable = sql` WHERE visible`;
mutable = runtime();
export const reassigned = sql` FOR SHARE`;
