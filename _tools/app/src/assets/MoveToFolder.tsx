import { useState } from "react";
import { FolderArrowDownIcon } from "@heroicons/react/24/outline";
import { useLibrary } from "../library/LibraryContext";
import type { ClassificationEntry } from "../library/types";
import { commandErrorMessage } from "../library/errorMessage";
import { breadcrumbPath } from "../shared/breadcrumb";
import { Button } from "../shared/ui/Button";
import { Dialog } from "../shared/ui/Dialog";
import { Select } from "../shared/ui/Select";

export function MoveToFolder({ ids, folders, disabled, onMoved }: {
  ids: string[]; folders: ClassificationEntry[]; disabled: boolean; onMoved: (label: string) => void;
}) {
  const { gateway } = useLibrary();
  const [selection, setSelection] = useState<string[] | null>(null);
  const [destination, setDestination] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  if (!folders.length) return null;
  const choices = selection ? folders.map(row => ({ id: row.id, path: breadcrumbPath(row, folders) }))
    .sort((a, b) => a.path.localeCompare(b.path, "ko")) : [];
  const chosen = choices.find(row => row.id === destination);
  const close = () => { if (!busy) setSelection(null); };
  async function move() {
    if (!selection || !chosen || busy) return;
    setBusy(true);
    setError(null);
    try {
      await gateway.setAssetClassification({ assetIds: selection, classificationId: chosen.id });
      setSelection(null);
      onMoved(`${selection.length}개를 ‘${chosen.path}’ 폴더로 옮겼어요.`);
    } catch (reason) {
      setError(commandErrorMessage(reason, "폴더로 옮기지 못했어요. 다시 시도해 주세요."));
    } finally { setBusy(false); }
  }
  return <>
    <Button size="sm" variant="ghost" aria-label="폴더 이동" disabled={disabled} onClick={() => {
      setDestination(""); setError(null); setSelection([...ids]);
    }}><FolderArrowDownIcon aria-hidden="true" /><span className="asset-selection-bar__label">폴더 이동</span></Button>
    {selection && <Dialog open title="폴더 이동" onClose={close}>
      <p>선택한 {selection.length}개의 폴더를 바꿔요. 캐릭터 연결은 별도로 관리돼요.</p>
      <Select label="옮길 폴더" value={destination} disabled={busy} onChange={event => setDestination(event.target.value)}>
        <option value="" disabled>폴더 선택</option>
        {choices.map(row => <option key={row.id} value={row.id}>{row.path}</option>)}
      </Select>
      {error && <p role="alert">{error}</p>}
      <div className="ui-dialog__actions">
        <Button variant="ghost" disabled={busy} onClick={close}>취소</Button>
        <Button variant="primary" disabled={busy || !chosen} onClick={() => void move()}>옮기기</Button>
      </div>
    </Dialog>}
  </>;
}
