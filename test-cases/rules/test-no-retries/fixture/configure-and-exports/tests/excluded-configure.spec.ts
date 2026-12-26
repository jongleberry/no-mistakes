import { test } from "@playwright/test";
import { remoteOptions } from "../src/configure-options";

test.describe.configure(remoteOptions);
