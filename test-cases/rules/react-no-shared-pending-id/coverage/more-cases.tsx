import { useRef, useState } from "react";
import * as NsAll from "./hooks/ns-reexport";
import useDefaultArrow from "./hooks/default-arrow";
import useDefaultAnon from "./hooks/default-anon";
import { readOnlyFetch } from "./hooks/raw";

interface Item {
  id: string;
  label: string;
}

declare function saveItem(id: string): Promise<void>;

export function MoreNamespaceCases({ items }: { items: Item[] }) {
  const a = useDefaultArrow();
  const b = useDefaultAnon();
  const c = NsAll.ReexportedNs.useAliasedHook();
  const d = NsAll.LocalRaw.useTupleMutation();
  const e = NsAll.RawNs.readOnlyFetch;
  void e;

  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button disabled={a.id === item.id} onClick={() => a.run(item.id)}>
            A
          </button>
          <button disabled={b.id === item.id} onClick={() => b.run(item.id)}>
            B
          </button>
          <button disabled={c.target === item.id} onClick={() => c.mutate(item.id)}>
            C
          </button>
          <button disabled={d[0] === item.id} onClick={() => d[1](item.id)}>
            D
          </button>
        </li>
      ))}
    </ul>
  );
}

export function MoreGuardsAndClears({ items }: { items: Item[] }) {
  const [one, setOne] = useState<string | null>(null);
  const [two, setTwo] = useState<string | null>(null);
  const [three, setThree] = useState<string | null>(null);
  const [four, setFour] = useState<string | null>(null);
  const [five, setFive] = useState<string | null>(null);
  const [six, setSix] = useState<string | null>(null);
  const [sSet, setSSet] = useState(new Set());
  const [sMap, setSMap] = useState(new Map());
  const [sObj, setSObj] = useState({});
  const [sArr, setSArr] = useState([]);
  const [sFlag, setSFlag] = useState(false);
  const ref = useRef<string | null>(null);
  const negLocked = null !== four;
  const dblLocked = !!four;
  void [sSet, setSSet, sMap, setSMap, sObj, setSObj, sArr, setSArr, sFlag, setSFlag, negLocked, dblLocked];

  async function saveOne(id: string) {
    if (one === id) return;
    setOne(id);
    try {
      await saveItem(id);
    } finally {
      setOne((prev) => {
        return prev === id ? null : prev;
      });
    }
  }
  async function saveTwo(id: string) {
    if (id === two) return;
    setTwo(id);
    try {
      await saveItem(id);
    } finally {
      setTwo(function (prev) {
        if (id === prev) {
          return null;
        }
        return prev;
      });
    }
  }
  async function saveThree(id: string) {
    setThree(id);
    try {
      await saveItem(id);
    } finally {
      setThree((prev) => (prev !== id ? prev : ""));
    }
  }
  async function saveFour(id: string) {
    ref.current = id;
    setFour(id);
    try {
      await saveItem(id);
    } finally {
      if (id === ref.current) setFour(null);
    }
  }
  async function saveFive(id: string) {
    const controller = new AbortController();
    setFive(id);
    try {
      await readOnlyFetch(id);
      if (!controller.signal.aborted) {
        setFive(null);
      }
    } finally {
      setFive(null);
    }
  }
  async function saveSix(id: string) {
    setSix(id);
    try {
      await NsAll.RawNs.readOnlyFetch(id);
    } finally {
      setSix(null);
    }
  }

  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <button disabled={one === item.id} onClick={() => saveOne(item.id)}>1</button>
          <button disabled={two === item.id} onClick={() => saveTwo(item.id)}>2</button>
          <button disabled={three === item.id} onClick={() => saveThree(item.id)}>3</button>
          <button disabled={negLocked || dblLocked || four === item.id} onClick={() => saveFour(item.id)}>4</button>
          <button disabled={five === item.id} onClick={() => saveFive(item.id)}>5</button>
          <button disabled={six === item.id} onClick={() => saveSix(item.id)}>6</button>
        </li>
      ))}
    </ul>
  );
}

export function DefaultDestructureCard({
  item = { id: "x", label: "x" },
  actions,
}: {
  item?: Item;
  actions: { target: string | null; mutate: (id: string) => Promise<void> };
}) {
  const { target = null, mutate } = actions;
  return (
    <button disabled={target === item.id} onClick={() => mutate(item.id)}>
      {item.label}
    </button>
  );
}

export function DefaultDestructureParent({ items }: { items: Item[] }) {
  const actions = NsAll.ReexportedNs.useAliasedHook();
  return (
    <ul>
      {items.map((item) => (
        <li key={item.id}>
          <DefaultDestructureCard item={item} actions={actions} />
        </li>
      ))}
    </ul>
  );
}
