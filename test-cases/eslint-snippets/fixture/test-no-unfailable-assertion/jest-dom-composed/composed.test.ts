import { screen } from "@testing-library/react";
import { expect } from "vitest";

expect(screen.getByRole("button")).toBeDefined();
