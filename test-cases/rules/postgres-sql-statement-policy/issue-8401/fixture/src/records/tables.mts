export const tables = {
  alpha: { table: 'alpha_accounts', idCol: 'alpha_id' },
  beta: { table: 'beta_accounts', idCol: 'beta_id' },
} as const;

export const flatTables = {
  alpha: 'alpha_accounts',
  beta: 'beta_accounts',
} as const;

export const deepTables = {
  alpha: { meta: { table: 'alpha_accounts' } },
  beta: { meta: { table: 'beta_accounts' } },
} as const;

export const satisfiedTables = ({
  alpha: { table: `alpha_accounts` },
  beta: { table: `beta_accounts` },
} as const) satisfies Record<string, { readonly table: string }>;

const namedLocal = {
  alpha: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
} as const;

export { namedLocal, namedLocal as aliasedExport };

export default {
  alpha: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
} as const;
