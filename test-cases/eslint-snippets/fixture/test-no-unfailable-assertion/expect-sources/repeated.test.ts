import { expect } from "vitest";
expect(result.id).toBe(result.id);
expect(item.id).toBe(item.id);

expect(result.id).toBe(item.id);
expect(item.id).toBe(item.name);
expect(read().id).toBe(read().id);
expect(item[key()]).toBe(item[key()]);
expect(item[index++]).toBe(item[index++]);
expect(item.id++).toBe(item.id++);
