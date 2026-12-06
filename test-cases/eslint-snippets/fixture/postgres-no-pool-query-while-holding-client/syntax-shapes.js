import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    class Box {
      field = id;
      method() {
        return this.field;
      }
      static {
        this.kind = "box";
      }
    }
    const box = new Box();
    const Inline = class {
      read() {
        return 1;
      }
    };
    do {
      break;
    } while (box.method() < 0);
    for (let index = 0; index < 1; index += 1) {
      if (index < 0) continue;
    }
    for (step = 0; step < 1; step += 1) {
      await client.query("select 1");
    }
    switch (new Inline().read()) {
      case 1:
        await client.query("select 1");
        break;
      case 2:
        await client.query("select 2");
      default:
        break;
    }
    const count = (0, box.field);
    let tally = 0;
    tally += 1;
    box.field += id;
    const label = flag ? `order ${id}` : `missing ${id}`;
    const copy = { ...box, label, meta: import.meta.url };
    void count;
    void copy;
    return await client.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}

function flag() {
  return false;
}

export * from "pg";
