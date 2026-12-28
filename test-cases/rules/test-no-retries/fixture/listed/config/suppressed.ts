import { build } from "external-config";

// no-mistakes-disable-next-line test-no-retries -- Checked by the package
export const next = () => build({});
export const line = () => build({}); // no-mistakes-disable-line test-no-retries -- Checked by the package
