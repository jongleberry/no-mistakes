import { readRows } from './rows.mjs';

const CAP = 100;

function replaceSlice(values: string[]) {
  values.slice = start => [values[start ?? 0]];
}

function customSlice() {
  return [];
}

export async function shadow(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    {
      const alias = other;
      replaceSlice(alias);
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function escapedAfter(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    {
      const alias = other;
      replaceSlice(alias);
    }
    replaceSlice(alias);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function escapedBefore(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    replaceSlice(alias);
    {
      const alias = other;
      console.log(alias.length);
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function shadowWriteClean(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    {
      const alias = other;
      alias.slice = customSlice;
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function writeAfterShadow(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    {
      const alias = other;
      alias.slice = customSlice;
    }
    alias.slice = customSlice;
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function nestedAliasEscape(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    {
      const inner = alias;
      replaceSlice(inner);
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function varHoistedEscape(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    {
      var alias = ids;
    }
    replaceSlice(alias);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function switchShadowClean(ids: string[], other: string[], mode: number) {
  for (let i = 0; i < ids.length; i += CAP) {
    const alias = ids;
    switch (mode) {
      case 0:
        const alias = other;
        replaceSlice(alias);
        break;
      default:
        break;
    }
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function varLoopCarriedWrite(ids: string[], other: string[]) {
  var alias = other;
  for (let i = 0; i < ids.length; i += CAP) {
    alias.slice = customSlice;
    var alias = ids;
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function varLoopCarriedEscape(ids: string[], other: string[]) {
  var alias = other;
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice(alias);
    var alias = ids;
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function varWithInnerLexicalShadowClean(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    {
      const alias = other;
      alias.slice = customSlice;
      replaceSlice(alias);
    }
    var alias = ids;
    await readRows(ids.slice(i, i + CAP));
  }
}
