//! Complete catalog generation against a real PostgreSQL cluster
//! (`NO_MISTAKES_TEST_POSTGRES_URL`; CI provides one and never skips these).
mod bounded;
mod check_supplement;
mod constraints_and_policies;
mod current_database;
mod edges;
mod enum_arrays;
mod facts;
mod inheritance;
mod markdown;
mod nullability;
mod parity;
mod rules;
mod shadowing;
mod static_schema_diff;
mod support;
mod time_zone;
