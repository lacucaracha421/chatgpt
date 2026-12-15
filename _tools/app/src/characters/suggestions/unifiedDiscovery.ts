import { suggestionName } from "./client";

export type Example = { assetId: string; contentHash: string; membershipOnly?: boolean; tag?: string };
export type Group = {
  seriesId: string;
  seriesName: string;
  images: Example[];
  seriesIndex: number;
  nearest: number[];
  strong: number;
  nameTag?: string | null;
  byName?: boolean;
  reviewIds?: string[];
  extraIds?: string[];
  later?: boolean;
};
export type Destination = { id: string; seriesId: string; name: string; revision: number; tags: string[] };
type Seed = Example & { seriesId: string; seriesName: string; score: number; tag: string };
export type Inbox = { seeds: Seed[]; targets: Destination[]; decided: [string, string][] };
export type Result = {
  groups: Group[]; targets?: Destination[]; skipped?: number;
  people?: [string, string, Example, string][];
};

export const groupKey = (g: Group) => JSON.stringify([g.seriesId, g.nameTag || null, g.nameTag ? null : g.images[0].assetId]);
export const signature = (g: Group) => JSON.stringify([groupKey(g), ...g.images.map(i => i.assetId).sort()]);
export const pair = (asset: string, target: string) => JSON.stringify([asset, target]);
export function matchTarget(targets: Destination[], tag?: string | null, name?: string | null) {
  const linked = tag ? targets.filter(t => t.tags.includes(tag)) : [];
  const matches = linked.length ? linked : targets.filter(t => name && t.name.trim().toLowerCase() === name.trim().toLowerCase());
  return matches.length === 1 ? matches[0] : undefined;
}

// Only a shared identity within one series joins two different appearances.
// A multi-person image can still be in more than one identity's selection.
export function unify(inbox: Inbox, scan: Result, decisions: Set<string>) {
  const targets = scan.targets ?? inbox.targets;
  const buckets = new Map<string, Group>();
  const tags = new Map<string, Set<string>>();
  const supported = new Set<string>();
  let serial = -1;
  function add(g: Group, ready: boolean) {
    const key = groupKey(g);
    if (ready) supported.add(key);
    const prior = buckets.get(key);
    if (!prior) {
      buckets.set(key, { ...g, images: [...g.images] });
      return;
    }
    for (const image of g.images) {
      const slot = prior.images.findIndex(i => i.assetId === image.assetId);
      if (slot < 0) prior.images.push(image);
      else if (image.membershipOnly) prior.images[slot] = { ...prior.images[slot], membershipOnly: true };
    }
    prior.reviewIds = [...(prior.reviewIds ?? []), ...(g.reviewIds ?? [])];
    prior.extraIds = [...(prior.extraIds ?? []), ...(g.extraIds ?? [])];
    if (prior.seriesIndex < 0 && g.seriesIndex >= 0) {
      Object.assign(prior, { seriesIndex: g.seriesIndex, nearest: g.nearest, strong: g.strong });
    }
  }
  function named(seriesId: string, seriesName: string, image: Example, nameTag: string, ready: boolean) {
    const names = tags.get(image.assetId) ?? new Set<string>();
    names.add(nameTag);
    tags.set(image.assetId, names);
    add({ seriesId, seriesName, nameTag, images: [image], seriesIndex: serial--, nearest: [], strong: 0 }, ready);
  }
  for (const { seriesId, seriesName, score, ...image } of inbox.seeds) {
    named(seriesId, seriesName, image, image.tag, !image.membershipOnly && score >= .98);
  }
  for (const [series, name, image, tag] of scan.people ?? []) named(series, name, image, tag, true);
  for (const group of scan.groups) {
    const names = new Set(group.images.flatMap(i => [...(tags.get(i.assetId) ?? [])]));
    if (group.nameTag) names.add(group.nameTag);
    if (names.size > 1) {
      // A conflicting name must not assign the whole visual cluster.
      const images = group.images.filter(i => !tags.has(i.assetId));
      if (images.length > 1) add({ ...group, nameTag: null, images }, false);
      continue;
    }
    add({ ...group, nameTag: [...names][0] }, true);
  }
  const groups: Group[] = [];
  for (const [key, group] of buckets) {
    const tag = group.nameTag;
    const target = tag && matchTarget(targets.filter(t => t.seriesId === group.seriesId), tag, suggestionName(tag));
    if (target) group.images = group.images.filter(i => !decisions.has(pair(i.assetId, target.id)));
    if (!group.images.length) continue;
    group.later = !supported.has(key) && (!tag || group.images.filter(i => !i.membershipOnly).length < 2);
    groups.push(group);
  }
  return groups.sort((a, b) => Number(!!b.nameTag) - Number(!!a.nameTag) || b.images.length - a.images.length);
}
