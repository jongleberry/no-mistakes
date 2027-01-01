const site = process.env.PUBLIC_URL ?? "https://localhost:3000/path";
const image = process.env.IMAGE_ORIGIN || "http://localhost:4321";
const chain = process.env.SITE_ORIGIN ?? process.env.PUBLIC_URL ?? "localhost";
const remote = process.env.PUBLIC_URL ?? "https://example.org";
const db = process.env.DATABASE_HOST ?? "localhost";
process.env.PUBLIC_URL = "http://localhost:3000";
const asset = import.meta.env.ASSET_ORIGIN || `[::1]:9000/a`;
const { PUBLIC_URL: base = "127.0.0.1" } = process.env;
const wrapped = (process?.env?.["PUBLIC_URL"]! as string) ?? ("localhost" satisfies string);
const first = process.env.PUBLIC_URL ?? process.env.OTHER ?? "localhost/path";
const last = process.env.OTHER || process.env.PUBLIC_URL || "http://[::1]";
const { SITE_ORIGIN = "https://127.0.0.1:8080" } = process.env;
const suffix = process.env.PUBLIC_URL || "localhost.example.org";
const prefix = process.env.PUBLIC_URL ?? "mylocalhost";
const dynamic = process.env[key] ?? "localhost";
const interpolated = process.env.PUBLIC_URL ?? `localhost:${port}`;
function local(process) {
  const { PUBLIC_URL = "localhost" } = process.env;
  return process.env.PUBLIC_URL || "localhost";
}
const unrelated = settings.env.PUBLIC_URL ?? "localhost";
const guarded = (process.env.PUBLIC_URL && enabled) || "localhost";
const user = process.env.PUBLIC_URL ?? "http://localhost:80@example.org";
// no-mistakes-disable-next-line no-localhost-env-fallback -- isolated development
const dev = process.env.PUBLIC_URL ?? "localhost";
const { [key]: unknown = "localhost", OTHER = "localhost", ...rest } = process.env;
const { PUBLIC_URL: external = "localhost" } = settings.env;
const { PUBLIC_URL: live = "https://example.org" } = process.env;
const { ["PUBLIC_URL"]: localSite = "localhost" } = process.env;
const portOnly = process.env.PUBLIC_URL && "localhost";
const { OTHER: regular } = process.env;
const more = process.env.DATABASE_HOST || process.env.PUBLIC_URL || "localhost";
