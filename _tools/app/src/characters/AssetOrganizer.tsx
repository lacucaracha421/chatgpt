import { useState } from "react";
import type { AssetView, ClassificationEntry } from "../library/types";
import { Button } from "../shared/ui/Button";
import { Dialog } from "../shared/ui/Dialog";
import { Menu } from "../shared/ui/Menu";
import type { CharacterTarget } from "./api";
import type { CharacterSeries } from "./hubApi";
import { ConfirmList } from "./ConfirmList";
import { CharacterSuggestionsOverview } from "./suggestions/CharacterSuggestions";
import "./AssetOrganizer.css";

export function AssetOrganizer({ folderlessCount, series, classifications, targets, extras, privacyMode, version, onNavigate, onChanged }: {
  folderlessCount?: number; series: CharacterSeries[]; classifications: ClassificationEntry[]; targets: CharacterTarget[]; extras: CharacterTarget[];
  privacyMode: boolean; version: number; onNavigate?: (view: AssetView) => void; onChanged: () => void;
}) {
  const [panel, setPanel] = useState<"confirm" | "suggest" | null>(null);
  const registered = new Set(series.map(row => row.classificationId));
  const choices = classifications.filter(row => registered.has(row.id) && !row.isContainer)
    .sort((a, b) => a.name.localeCompare(b.name, "ko"));
  return <>
    <div className="asset-organizer" role="group" aria-label="캐릭터 정리">
      <Button size="sm" onClick={() => setPanel("confirm")}>자동 분류 확인</Button>
      <Button size="sm" onClick={() => setPanel("suggest")}>새 캐릭터 제안</Button>
      {choices.length > 0 && onNavigate && <Menu label="시리즈별 미정리" trigger="시리즈별 미정리" items={choices.map(row => ({
        id: row.id, label: row.name, onSelect: () => onNavigate({ kind: "classification", classificationId: row.id, organize: true }),
      }))} />}
    </div>
    <h3 className="asset-organizer__title">폴더 미지정{folderlessCount !== undefined && ` · ${folderlessCount.toLocaleString()}개`}</h3>
    {panel === "confirm" && <ConfirmList targets={[...targets, ...extras]} classifications={classifications}
      privacyMode={privacyMode} onClose={() => setPanel(null)} onChanged={onChanged} />}
    {panel === "suggest" && <Dialog open variant="wide" title="새 캐릭터 제안" onClose={() => setPanel(null)}>
      <CharacterSuggestionsOverview version={version} privacyMode={privacyMode} onSaved={onChanged} onDiscoverySaved={onChanged} />
    </Dialog>}
  </>;
}
