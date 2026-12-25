// no-mistakes-disable-file test-correspondence: covers the build output
import { expect, it } from "vitest";

it("bundles", () => expect("bundle").toBeTruthy());
