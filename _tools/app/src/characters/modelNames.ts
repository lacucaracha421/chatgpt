// The separately licensed index includes exact tag qualifiers. A translated label
// is display text, never an identity key. See public/character-names-NOTICE.txt.
import raw from "./modelNamesKo.json?raw";

let index: { names: Record<string, string>; estimated: Set<string> } | undefined;

export function modelName(tag: string) {
  if (!index) {
    const data = JSON.parse(raw);
    index = { names: data.names, estimated: new Set(data.estimated) };
  }
  if (!Object.prototype.hasOwnProperty.call(index.names, tag)) return undefined;
  return { name: index.names[tag], estimated: index.estimated.has(tag) };
}
