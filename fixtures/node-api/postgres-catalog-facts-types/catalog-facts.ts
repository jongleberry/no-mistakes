import type {
  PostgresCatalogPolicyCommand,
  PostgresCatalogPolicyDetails,
  PostgresCatalogRowSecurity,
  PostgresCatalogUniqueConstraint,
  PostgresCompleteCatalog,
  PostgresCompleteCatalogUniqueConstraint,
  PostgresOrderingCatalog,
} from "no-mistakes";

export function inspectCompleteCatalog(catalog: PostgresCompleteCatalog): {
  unique: PostgresCompleteCatalogUniqueConstraint;
  uniqueDefinition: string | undefined;
  rowSecurity: PostgresCatalogRowSecurity | undefined;
  policyCommand: PostgresCatalogPolicyCommand | undefined;
  policyDetails: PostgresCatalogPolicyDetails | undefined;
  roles: string[] | undefined;
  usingExpr: string | null | undefined;
  withCheckExpr: string | null | undefined;
} {
  const table = catalog.tables.accounts;
  const unique = table.uniqueConstraints.accounts_email_key;
  const rowSecurity = table.rowSecurity;
  const policyDetails = rowSecurity?.policyDetails?.tenant_isolation;
  return {
    unique,
    uniqueDefinition: unique.definition,
    rowSecurity,
    policyCommand: rowSecurity?.policies.tenant_isolation,
    policyDetails,
    roles: policyDetails?.roles,
    usingExpr: policyDetails?.using,
    withCheckExpr: policyDetails?.withCheck,
  };
}

export function inspectOrderingCatalog(catalog: PostgresOrderingCatalog): PostgresCatalogUniqueConstraint {
  const table = catalog.tables.accounts;
  const unique = table.uniqueConstraints.accounts_email_key;
  // @ts-expect-error ordering catalogs do not expose unique constraint definitions
  void unique.definition;
  // @ts-expect-error ordering catalogs do not expose row security metadata
  void table.rowSecurity;
  return unique;
}
