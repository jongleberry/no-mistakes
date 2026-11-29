import { expect as baseExpect } from "vitest";
import { findById } from "./query-like-data";
import * as data from "./query-like-data";

baseExpect(findById(1)).toBeDefined();
baseExpect(data.getByText("saved")).toBeTruthy();
