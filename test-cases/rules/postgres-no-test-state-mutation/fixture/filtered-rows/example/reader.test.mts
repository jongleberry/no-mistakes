import { it } from "vitest";
import { books, hidden } from "./library.test.mts";

const visible = books.filter(({ genre }) => !hidden.includes(genre));
it.each(visible)("read", ({ shelf }) => read(shelf));
it.each(books.filter(({ genre }) => genre !== "poetry"))("check", ({ shelf }) => check(shelf));
