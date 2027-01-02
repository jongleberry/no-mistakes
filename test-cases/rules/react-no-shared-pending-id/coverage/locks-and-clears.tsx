import { useRef, useState, useTransition } from "react";

interface Row {
  id: string;
  name: string;
}

declare function saveItem(id: string): Promise<void>;

export function QuietLockForms({ rows }: { rows: Row[] }) {
  const [busyA, setBusyA] = useState<string | null>(null);
  const [busyB, setBusyB] = useState<string | null>(null);
  const [busyC, setBusyC] = useState<string | null>(null);
  const [busyD, setBusyD] = useState<string | null>(null);
  const [busyE, setBusyE] = useState<string | null>(null);
  const [isPending, startTransition] = useTransition();
  const activeRef = useRef<string | null>(null);
  const anyBusy = busyC !== null;

  async function runA(id: string) {
    setBusyA(id);
    try {
      await saveItem(id);
    } finally {
      setBusyA(null);
    }
  }
  async function runB(id: string) {
    setBusyB(id);
    try {
      await saveItem(id);
    } finally {
      setBusyB(null);
    }
  }
  async function runC(id: string) {
    setBusyC(id);
    try {
      await saveItem(id);
    } finally {
      setBusyC(null);
    }
  }
  async function runD(id: string) {
    if (busyD !== null) return;
    setBusyD(id);
    try {
      await saveItem(id);
    } finally {
      setBusyD(null);
    }
  }
  function runE(id: string) {
    if (isPending) {
      return;
    }
    startTransition(async () => {
      activeRef.current = id;
      setBusyE(id);
      try {
        await saveItem(id);
      } finally {
        if (activeRef.current === id) {
          setBusyE(null);
        }
      }
    });
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button disabled={Boolean(busyA) || busyA === row.id} onClick={() => runA(row.id)}>
            A
          </button>
          <button disabled={!!busyB || busyB === row.id} onClick={() => runB(row.id)}>
            B
          </button>
          <button disabled={anyBusy || null !== busyC || busyC === row.id} onClick={() => runC(row.id)}>
            C
          </button>
          <button disabled={busyD === row.id} onClick={() => runD(row.id)}>
            D
          </button>
          <button disabled={busyE === row.id} onClick={() => runE(row.id)}>
            E
          </button>
        </li>
      ))}
    </ul>
  );
}

export function QuietConditionalClears({ rows }: { rows: Row[] }) {
  const [one, setOne] = useState<string | null>(null);
  const [two, setTwo] = useState<string | null>(null);
  const [three, setThree] = useState<string | null>(null);
  const [four, setFour] = useState<string | null>(null);
  const ref = useRef<string | null>(null);

  async function saveOne(id: string) {
    setOne(id);
    try {
      await saveItem(id);
    } finally {
      setOne((prev) => {
        if (prev === id) return null;
        return prev;
      });
    }
  }
  async function saveTwo(id: string) {
    setTwo(id);
    try {
      await saveItem(id);
    } finally {
      setTwo(function (prev) {
        return prev !== id ? prev : undefined;
      });
    }
  }
  async function saveThree(id: string) {
    setThree(id);
    try {
      await saveItem(id);
    } finally {
      setThree((prev) => (id === prev ? void 0 : prev));
    }
  }
  async function saveFour(id: string) {
    ref.current = id;
    setFour(id);
    try {
      await saveItem(id);
    } finally {
      if (ref.current === id) setFour(null);
    }
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button disabled={one === row.id} onClick={() => saveOne(row.id)}>1</button>
          <button disabled={two === row.id} onClick={() => saveTwo(row.id)}>2</button>
          <button disabled={three === row.id} onClick={() => saveThree(row.id)}>3</button>
          <button disabled={four === row.id} onClick={() => saveFour(row.id)}>4</button>
        </li>
      ))}
    </ul>
  );
}

export function QuietCollectionsAndBool({ rows }: { rows: Row[] }) {
  const [mapIds, setMapIds] = useState<Map<string, boolean>>(() => new Map());
  const [arrIds, setArrIds] = useState<string[]>([]);
  const [recIds, setRecIds] = useState<Readonly<Record<string, boolean>>>({});
  const [idxIds, setIdxIds] = useState<{ [k: string]: boolean }>({});
  const [flag, setFlag] = useState<boolean>(false);

  async function toggle(id: string) {
    setFlag(true);
    setMapIds((m) => new Map(m));
    setArrIds((a) => [...a, id]);
    setRecIds((r) => ({ ...r, [id]: true }));
    setIdxIds((r) => ({ ...r, [id]: true }));
    try {
      await saveItem(id);
    } finally {
      setFlag(false);
    }
  }

  return (
    <ul>
      {rows.map((row) => (
        <li key={row.id}>
          <button
            disabled={flag || mapIds.get(row.id) || arrIds.includes(row.id) || recIds[row.id] || idxIds[row.id]}
            onClick={() => toggle(row.id)}
          >
            {row.name}
          </button>
        </li>
      ))}
    </ul>
  );
}
