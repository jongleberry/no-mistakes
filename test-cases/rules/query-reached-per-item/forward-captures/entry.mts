import { readRows } from './rows.mjs';

const CAP = 100;
function customSlice() { return []; }

export async function captured(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    ids.map(async () => {
      await Promise.resolve();
      alias.slice = customSlice;
    });
    const alias = ids;
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function mutable(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    ids.map(async () => {
      await Promise.resolve();
      alias.slice = customSlice;
    });
    let alias = ids;
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function shadow(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    {
      ids.map(async () => {
        await Promise.resolve();
        alias.slice = customSlice;
      });
      const alias = other;
    }
    const alias = ids;
    await readRows(ids.slice(i, i + CAP));
  }
}

function replaceSlice(values: string[]) {
  values.slice = start => [values[start ?? 0]];
}

export async function helper(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    {
      ids.map(async () => {
        await Promise.resolve();
        replaceSlice(alias);
      });
      const alias = ids;
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function otherHelper(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    {
      ids.map(async () => {
        await Promise.resolve();
        replaceSlice(alias);
      });
      const alias = other;
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function rebound(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    ids.map(async () => {
      await Promise.resolve();
      alias = [];
    });
    let alias = ids;
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function sourceRebound(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    ids.map(async () => {
      await Promise.resolve();
      ids = [];
    });
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function fallthrough(ids: string[], mode: number) {
  for (let i = 0; i < ids.length; i += CAP) {
    switch (mode) {
      case 0:
        ids.map(async () => {
          await Promise.resolve();
          alias.slice = customSlice;
        });
      default:
        const alias = ids;
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function unrelated(ids: string[], other: string[], mode: number) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    switch (mode) {
      case 0:
        ids.map(async () => {
          await Promise.resolve();
          alias.slice = customSlice;
        });
      default:
        const alias = other;
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function readOnly(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    {
      ids.map(async () => {
        await Promise.resolve();
        alias.includes('x');
      });
      const alias = ids;
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function exposedArgument(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    {
      ids.map(async () => {
        await Promise.resolve();
        alias.includes((replaceSlice(alias), 'x'));
      });
      const alias = ids;
    }
    await readRows(ids.slice(i, i + CAP));
  }
}
