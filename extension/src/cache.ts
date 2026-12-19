// A small bounded cache for results keyed by document and version, so cursor moves within one version do not respawn dc.

export class Cache<V> {
  private map = new Map<string, V>();
  private max: number;
  constructor(max = 200) {
    this.max = max;
  }

  get(key: string): V | undefined {
    const v = this.map.get(key);
    if (v !== undefined) {
      this.map.delete(key);
      this.map.set(key, v); // most recently used goes last
    }
    return v;
  }

  set(key: string, value: V): void {
    this.map.delete(key);
    this.map.set(key, value);
    if (this.map.size > this.max) this.map.delete(this.map.keys().next().value as string);
  }

  /** Forgets every entry whose key starts with the prefix, such as one document. */
  deletePrefix(prefix: string): void {
    for (const k of [...this.map.keys()]) if (k.startsWith(prefix)) this.map.delete(k);
  }

  clear(): void {
    this.map.clear();
  }
}

/** Calls `fn` once, `ms` after the last call to the returned function. */
export function debounce<A extends unknown[]>(fn: (...a: A) => void, ms: () => number): (...a: A) => void {
  let t: ReturnType<typeof setTimeout> | undefined;
  return (...a) => {
    clearTimeout(t);
    t = setTimeout(() => fn(...a), ms());
  };
}
