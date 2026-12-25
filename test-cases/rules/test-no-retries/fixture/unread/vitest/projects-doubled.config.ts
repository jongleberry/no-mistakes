import { defineConfig } from "vitest/config";

// The list doubles in each line, so the rule stops reading it at a bound.
const a = [{ test: { name: "unit", retry: 0 } }];
const b = [...a, ...a];
const c = [...b, ...b];
const d = [...c, ...c];
const e = [...d, ...d];
const f = [...e, ...e];
const g = [...f, ...f];
const h = [...g, ...g];
const i = [...h, ...h];
const j = [...i, ...i];
const k = [...j, ...j];

export default defineConfig({ test: { projects: k } });
