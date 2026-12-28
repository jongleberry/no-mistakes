import { test } from "bun:test";
import { callback, makeOptions } from "./options";

const override = { retry: 0 };
test("const override", () => {}, override);

test("built options", () => {}, makeOptions());
test("object spread built", () => {}, { ...makeOptions() });

const key = "timeout";
test("computed key", () => {}, { [key]: 5000 });

const parts = [{}];
test("spread argument", () => {}, ...parts);

test("retry then unread spread", () => {}, { retry: 0, ...makeOptions() });

test("opaque options first", makeOptions(), () => {});
test("opaque options and callback", makeOptions(), callback);

const mutable = { timeout: 5000 };
mutable.retry = 0;
test("mutable const", () => {}, mutable);

test("unread spread then retry", () => {}, { ...makeOptions(), retry: 0 });
