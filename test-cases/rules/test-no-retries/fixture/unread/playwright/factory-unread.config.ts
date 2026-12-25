import { defineConfig } from "@playwright/test";
import { createPart } from "../config/factories";

export default defineConfig(createPart());
