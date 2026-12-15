import { expect } from "vitest";

declare function read(): string;
declare const row: Record<string, number>;
declare const other: Record<string, number>;
declare let mutableKey: string;
declare const ambientKey: string;
declare const count: number;
declare const limit: number;

const key = "id";
const nextKey = read();

// Positive cases
expect(row[key]).toBe(row[key]);
expect(row[nextKey]).toEqual(row[nextKey]);
expect(count > 0).toBe(count > 0);
expect(row[key] >= 1).toBe(row[key] >= 1);
expect(count === limit).toStrictEqual(count === limit);

// Counterexamples
expect(row[mutableKey]).toBe(row[mutableKey]);
expect(row[ambientKey]).toBe(row[ambientKey]);
expect(row[key]).toBe(other[key]);
expect(row[key]).toBe(row[nextKey]);
expect(count > 0).toBe(count >= 0);
expect(count > 0).toBe(limit > 0);
expect(count > 0).toBe(count > 1);
expect(count + 1).toBe(count + 1);
expect(read() > "a").toBe(read() > "a");
