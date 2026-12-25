import shared from "@acme/vitest-config";

/** Every package of this repository starts from the shared config. */
export function createConfig(options: { environment: string }) {
  return shared.extend(options);
}
