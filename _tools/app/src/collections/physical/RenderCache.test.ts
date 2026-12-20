import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { RenderCache, type RenderResult } from "./RenderCache";
import { type SnapshotStore } from "./snapshotStore";
import { coverKey } from "./collectibleRuntime";
const caches: RenderCache[] = [];
const create = vi.fn(), revoke = vi.fn();
const result = (bytes = 64): RenderResult => ({ blob: new Blob([new Uint8Array(bytes)], { type: "image/png" }), width: 4, height: 4 });
beforeEach(() => { vi.useFakeTimers(); let id=0; create.mockImplementation(()=>`blob:fixture-${++id}`); vi.stubGlobal("URL", { createObjectURL:create, revokeObjectURL:revoke }); });
afterEach(() => { for(const cache of caches.splice(0)) cache.clear(); vi.useRealTimers(); vi.unstubAllGlobals(); vi.clearAllMocks(); });
function fresh(entries=64, bytes=24*1024*1024, store: SnapshotStore | null = null) { const cache=new RenderCache({entries,bytes,pending:96},store); caches.push(cache); return cache; }
/** Stands in for IndexedDB: it survives a new RenderCache like the webview's storage survives a restart. */
function memoryStore() {
  const saved=new Map<string,RenderResult>();
  const store={ saved, get:vi.fn(async (key:string)=>saved.get(key)??null), put:vi.fn((key:string,value:RenderResult)=>{ saved.set(key,value); }) };
  return store;
}

describe("bounded collectible cache", () => {
  it("deduplicates one raster and keeps it alive until readers release it", async () => {
    const cache=fresh(1,64),produce=vi.fn(async()=>result()),a=vi.fn(),b=vi.fn();
    const releaseA=cache.acquire("a",produce,a); const releaseB=cache.acquire("a",produce,b);
    await vi.runAllTimersAsync();
    expect(produce).toHaveBeenCalledOnce(); expect(a.mock.calls[0][0].url).toBe(b.mock.calls[0][0].url);
    releaseA(); expect(revoke).not.toHaveBeenCalled();
    releaseB(); cache.acquire("b",produce,vi.fn()); await vi.runAllTimersAsync();
    expect(revoke).toHaveBeenCalledWith("blob:fixture-1"); expect(cache.stats().entries).toBe(1); expect(cache.stats().bytes).toBe(64);
  });
  it("never exceeds the decoded budget or revokes a pinned raster", async () => {
    const cache=fresh(2,128),releaseA=cache.acquire("a",async()=>result(),vi.fn());
    cache.acquire("b",async()=>result(),vi.fn()); await vi.runAllTimersAsync();
    const overflow=vi.fn(); cache.acquire("c",async()=>result(),overflow); await vi.runAllTimersAsync();
    expect(overflow).toHaveBeenCalledWith(null); expect(cache.stats().bytes).toBe(128); expect(revoke).not.toHaveBeenCalled();
    releaseA(); cache.acquire("c",async()=>result(),vi.fn()); await vi.runAllTimersAsync();
    expect(cache.stats().entries).toBe(2); expect(cache.stats().bytes).toBe(128); expect(revoke).toHaveBeenCalledOnce();
  });
});
it("keys include library, source revision, renderer and resolution", () => {
  const a={kind:"book" as const,scope:"library-a",src:"cover",revision:"one",pixels:256};
  for(const change of [{scope:"library-b"},{revision:"two"},{pixels:320},{kind:"game" as const}]) expect(coverKey(a)).not.toBe(coverKey({...a,...change}));
});

describe("persistent snapshots", () => {
  it("renders on a store miss or a failing store", async () => {
    const store=memoryStore(); store.get.mockRejectedValueOnce(new Error("quota"));
    const cache=fresh(64,24*1024*1024,store),produce=vi.fn(async()=>result()),a=vi.fn(),b=vi.fn();
    cache.acquire("broken",produce,a); cache.acquire("missing",produce,b); await vi.runAllTimersAsync();
    expect(produce).toHaveBeenCalledTimes(2); expect(a.mock.calls[0][0]).not.toBeNull(); expect(b.mock.calls[0][0]).not.toBeNull();
  });
  it("drops a lookup whose cover left before the store answered", async () => {
    const store=memoryStore(); store.saved.set("gone",result());
    const cache=fresh(64,24*1024*1024,store),notify=vi.fn();
    cache.acquire("gone",async()=>result(),notify)(); await vi.runAllTimersAsync();
    expect(notify).not.toHaveBeenCalled(); expect(cache.stats().entries).toBe(0);
  });
});
// Deterministic harness for the Collections list: scroll down N screens, then back up (renders = producer calls).
async function scrollBackRenders(cache: RenderCache, screens: number, perScreen: number, blobBytes: number) {
  let renders=0;
  const visit=async(screen:number)=>{
    const releases=Array.from({length:perScreen},(_,index)=>cache.acquire(`cover-${screen}-${index}`,async()=>{ renders++; return result(blobBytes); },vi.fn()));
    await vi.runAllTimersAsync(); for(const release of releases) release();
  };
  for(let screen=0;screen<screens;screen++) await visit(screen);
  const firstPass=renders;
  for(let screen=screens-1;screen>=0;screen--) await visit(screen);
  return { firstPass, scrollBack:renders-firstPass };
}
describe("scroll-back harness", () => {
  it("never holds more than the memory budget", async () => {
    const cache=fresh(256,1_000_000);
    await scrollBackRenders(cache,4,36,150_000);
    expect(cache.stats().bytes).toBeLessThanOrEqual(1_000_000); expect(cache.stats().entries).toBeLessThanOrEqual(6);
  });
});
