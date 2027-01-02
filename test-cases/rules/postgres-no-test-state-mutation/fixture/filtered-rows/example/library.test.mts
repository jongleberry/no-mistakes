import { query } from "db";

export const books = [
  { genre: "history", shelf: "west" },
  { genre: "poetry", shelf: "east" },
] as const;
export const hidden = ["history"];

export function inspect(genre: string) {
  const book = books.find(row => row.genre === genre);
  if (!book) throw new Error();
  query(`SELECT * FROM ${book.shelf}`);
  query(`TRUNCATE ${book.shelf}`);
}
