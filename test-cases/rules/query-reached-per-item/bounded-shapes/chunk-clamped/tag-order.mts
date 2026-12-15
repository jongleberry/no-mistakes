import { SQL as sqlTag } from 'sql-template-strings';
declare function read(...args: unknown[]): Promise<void>;
const CAP = 100;

class Block {
  static { void this.run(['a']); }
  static async run(ids: string[]) {
    for (let i = 0; i < ids.length; i += CAP) {
      const chunk = ids.slice(i, i + CAP);
      await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
    }
  }
}

class Field {
  static eager = this.run(['a']);
  static async run(ids: string[]) {
    for (let i = 0; i < ids.length; i += CAP) {
      const chunk = ids.slice(i, i + CAP);
      await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
    }
  }
}

let callback = async (ids: string[]) => {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
};
void callback(['a']);
const tag = sqlTag, started = run(['a']);
callback = async (ids: string[]) => {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
};
void callback(['a']);

async function run(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}
