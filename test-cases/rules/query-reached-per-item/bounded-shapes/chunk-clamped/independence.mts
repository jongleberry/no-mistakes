import { SQL as sqlTag } from 'sql-template-strings';
declare function read(...args: unknown[]): Promise<void>;
const CAP = 100;

class Metadata {
  static label = this.name;
  static async run(ids: string[]) {
    for (let i = 0; i < ids.length; i += CAP) {
      const chunk = ids.slice(i, i + CAP);
      await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
    }
  }
}

class Getter {
  static label = this.name;
  static get name() {
    void this.run(['a']);
    return 'batch';
  }
  static async run(ids: string[]) {
    for (let i = 0; i < ids.length; i += CAP) {
      const chunk = ids.slice(i, i + CAP);
      await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
    }
  }
}

const tag = sqlTag;
void Metadata.run(['a']);
