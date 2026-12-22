export const mutableRecord = {
  alpha: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
};

export const annotatedRecord: Record<string, { table: string }> = {
  alpha: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
} as const;

declare const extra: Record<string, { table: string }>;

export const spreadRecord = {
  ...extra,
  alpha: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
} as const;

export let reassignedRecord = {
  alpha: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
} as const;
reassignedRecord = {
  alpha: { table: 'other_alpha' },
  beta: { table: 'other_beta' },
} as const;

export const mutatedInExporter = {
  alpha: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
} as const;
(mutatedInExporter as { alpha: { table: string } }).alpha.table = 'other_accounts';

export const partialFieldRecord = {
  alpha: { table: 'alpha_accounts' },
  beta: { other: 'beta_accounts' },
} as const;

declare function runtimeTable(): string;

export const nonLiteralValueRecord = {
  alpha: { table: 'alpha_accounts' },
  beta: { table: runtimeTable() },
} as const;

export const widenedValueRecord = {
  alpha: { table: 'alpha_accounts' as string },
  beta: { table: 'beta_accounts' },
} as const;

declare const dynamicKey: string;

export const computedKeyRecord = {
  [dynamicKey]: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
} as const;

export const arrayValueRecord = {
  alpha: ['alpha_accounts'],
  beta: ['beta_accounts'],
} as const;
