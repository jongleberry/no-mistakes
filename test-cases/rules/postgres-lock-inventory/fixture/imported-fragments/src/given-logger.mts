import sql, { type SQLStatement } from "sql-template-strings";

export const console = {
  info(statement: SQLStatement) {
    statement.append(sql` FOR UPDATE`);
  },
};

export const JSON = {
  stringify(statement: SQLStatement) {
    statement.append(sql` FOR UPDATE`);
    return "";
  },
};
