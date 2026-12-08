export const MIGRATION_TABLE = "schema_migrations";

export function validateSchema(): void {
  if (!MIGRATION_TABLE) {
    throw new Error("missing migration table");
  }
}
