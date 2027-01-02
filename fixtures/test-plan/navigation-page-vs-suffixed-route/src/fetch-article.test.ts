import { test } from "vitest";
import { fetchArticle } from "./fetch-article";
test("fetch article", () => {
  fetchArticle("hello");
});
