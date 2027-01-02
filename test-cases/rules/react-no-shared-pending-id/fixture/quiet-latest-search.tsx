import { useState } from "react";

interface QueryTab {
  key: string;
  label: string;
}

export function LatestSearchReads({ tabs }: { tabs: QueryTab[] }) {
  const [loadingKey, setLoadingKey] = useState<string | null>(null);

  async function handleSearch(key: string) {
    const controller = new AbortController();
    setLoadingKey(key);
    try {
      await fetch(`/api/search?key=${key}`, { signal: controller.signal });
    } finally {
      setLoadingKey(null);
    }
  }

  return (
    <div>
      {tabs.map((tab) => (
        <button
          key={tab.key}
          type="button"
          disabled={loadingKey === tab.key}
          onClick={() => handleSearch(tab.key)}
        >
          {tab.label}
        </button>
      ))}
    </div>
  );
}
