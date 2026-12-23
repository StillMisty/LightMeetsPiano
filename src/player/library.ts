import type { Score } from "./score.ts";

export type LibraryItem = Omit<Score, "notes"> & {
  id: string;
  updated: number;
  noteCount: number;
};

// Preserve selection order even when a long score takes longer to hash.
let pending = Promise.resolve();
function ordered<T>(operation: () => Promise<T>): Promise<T> {
  const result = pending.then(operation);
  pending = result.then(
    () => undefined,
    () => undefined,
  );
  return result;
}

function transact<T>(
  mode: "readonly" | "readwrite",
  run: (items: IDBObjectStore, scores: IDBObjectStore) => () => T,
): Promise<T> {
  return new Promise((resolve, reject) => {
    const open = indexedDB.open("LightMeetsPiano-library", 1);
    let blocked = false;
    open.onblocked = () => {
      blocked = true;
      reject(Error("歌单正在被其他窗口占用"));
    };
    open.onerror = () => reject(open.error);
    open.onupgradeneeded = () => {
      if (blocked) return open.transaction?.abort();
      const items = open.result.createObjectStore("items", { keyPath: "id" });
      items.createIndex("updated", "updated");
      open.result.createObjectStore("scores");
    };
    open.onsuccess = () => {
      const db = open.result;
      let tx: IDBTransaction | undefined;
      try {
        if (blocked) return;
        const transaction = db.transaction(["items", "scores"], mode);
        tx = transaction;
        transaction.onabort = () =>
          reject(transaction.error ?? Error("歌单读写失败"));
        const result = run(tx.objectStore("items"), tx.objectStore("scores"));
        transaction.oncomplete = () => {
          try {
            resolve(result());
          } catch (error) {
            reject(error);
          }
        };
      } catch (error) {
        tx?.abort();
        reject(error);
      } finally {
        // Existing transactions finish normally after close().
        db.close();
      }
    };
  });
}

async function scoreId(json: string): Promise<string> {
  const hash = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(json),
  );
  return Array.from(new Uint8Array(hash), (n) =>
    n.toString(16).padStart(2, "0"),
  ).join("");
}

export function listScores(): Promise<LibraryItem[]> {
  return ordered(() =>
    transact("readonly", (items) => {
      const all: IDBRequest<LibraryItem[]> = items.index("updated").getAll();
      return () => all.result.reverse();
    }),
  );
}

export async function rememberScore(score: Score): Promise<LibraryItem> {
  // Snapshot the normalized score, excluding file names, paths and UI state.
  const { title, author, transcribedBy, duration, notes } = score;
  const metadata = { title, author, transcribedBy, duration };
  const noteCount = notes.length;
  const json = JSON.stringify({ ...metadata, notes });
  return ordered(async () => {
    const id = await scoreId(json);
    const item = { ...metadata, noteCount, id, updated: 0 };
    return transact("readwrite", (items, scores) => {
      // Read and advance the clock in the same write transaction across windows.
      const last = items.index("updated").openKeyCursor(null, "prev");
      last.onsuccess = () => {
        item.updated = Math.max(Date.now(), Number(last.result?.key ?? 0) + 1);
        items.put(item);
        scores.put(json, id);
      };
      return () => item;
    });
  });
}

export function readScore(id: string): Promise<Score | undefined> {
  return ordered(async () => {
    const json = await transact<unknown>("readonly", (_, scores) => {
      const request = scores.get(id);
      return () => request.result;
    });
    if (json === undefined) return undefined;
    if (typeof json !== "string" || (await scoreId(json)) !== id)
      throw Error("已保存的琴谱损坏，请重新导入");
    return JSON.parse(json);
  });
}

export function removeScore(id: string): Promise<void> {
  return ordered(() =>
    transact("readwrite", (items, scores) => {
      items.delete(id);
      scores.delete(id);
      return () => undefined;
    }),
  );
}
