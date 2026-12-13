import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { nativeDropClientPoint } from "../app/workspaceDragTargets";
import { claimNativeDrop } from "../ingestion/dropClaims";
import { subscribeToTauriDrops } from "../ingestion/useFileDrop";
import { Button } from "../shared/ui/Button";
import { Select } from "../shared/ui/Select";
import { SettingsGroup, SettingsRow } from "../shared/ui/SettingsRow";
import { Switch } from "../shared/ui/Switch";
import { useDelayedBusy } from "../shared/useDelayedBusy";
import { kimPine, motions, playback, usePetSettings, WORKING, type PetInfo, type PetSettings } from "./pet";
import { PetSprite } from "./PetSprite";
import "./settings.css";

export function DesktopPetSettings() {
  const { settings, setSettings, error, setError } = usePetSettings();
  const [pets, setPets] = useState<PetInfo[]>([kimPine]);
  const [row, setRow] = useState(WORKING);
  const [replay, setReplay] = useState(0);
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [over, setOver] = useState(false);
  const delayed = useDelayedBusy(busy || !settings);
  const panel = useRef<HTMLDivElement>(null);
  const saving = useRef(false);

  useEffect(() => {
    let active = true;
    void invoke<PetInfo[]>("desktop_pet_list").then(items => {
      if (active) setPets(current => [...current, ...items.filter(item => !current.some(p => p.id === item.id))]);
    }).catch(() => { if (active) setError("이 PC에 저장한 펫을 불러오지 못했어요."); });
    return () => { active = false; };
  }, [setError]);

  async function run(action: () => Promise<void>) {
    if (saving.current) return;
    saving.current = true;
    setBusy(true);
    setNotice("");
    setError("");
    try { await action(); }
    catch (cause) { setError(typeof cause === "string" ? cause : "펫 설정을 적용하지 못했어요. 다시 시도해 주세요."); }
    finally { saving.current = false; setBusy(false); }
  }
  const save = async (patch: Partial<PetSettings>) => setSettings(await invoke<PetSettings>("desktop_pet_settings", { patch }));
  const update = (patch: Partial<PetSettings>) => { void run(() => save(patch)); };

  async function importPet(paths?: string[]) {
    const picked = paths ?? await open({ title: "펫 ZIP 가져오기", multiple: false, filters: [{ name: "펫 ZIP", extensions: ["zip"] }] });
    if (!picked) return;
    const files = Array.isArray(picked) ? picked : [picked];
    if (files.length !== 1 || !/\.zip$/i.test(files[0])) {
      setError("펫 ZIP 파일을 한 개씩 넣어 주세요.");
      return;
    }
    const pet = await invoke<PetInfo>("import_desktop_pet", { path: files[0] });
    if (pet.id !== kimPine.id) setPets(current => [...current.filter(p => p.id !== pet.id), pet]);
    await save({ petId: pet.id });
    setRow(WORKING);
    setNotice(`${pet.name} 선택됨`);
  }
  const drop = useRef((paths: string[]) => { void run(() => importPet(paths)); });
  drop.current = paths => { void run(() => importPet(paths)); };
  useEffect(() => {
    const node = panel.current!;
    const release = claimNativeDrop(node);
    let active = true;
    let stop: (() => void) | undefined;
    void subscribeToTauriDrops(event => {
      if (!active) return;
      if (!("position" in event)) { setOver(false); return; }
      const { x, y } = nativeDropClientPoint(event.position);
      const inside = node.contains(document.elementFromPoint(x, y));
      setOver(inside && event.type !== "drop");
      if (inside && event.type === "drop") drop.current(event.paths);
    }).then(unlisten => { if (active) stop = unlisten; else unlisten(); }).catch(() => undefined);
    return () => { active = false; release(); stop?.(); };
  }, []);

  const current = pets.find(p => p.id === settings?.petId);
  const motion = settings && playback(settings, row);
  const disabled = busy || !settings;
  return <div className="settings-view__section pet-settings" ref={panel} data-over={over || undefined}>
    <header className="settings-view__header"><h2>바탕화면 펫</h2></header>
    {error && <p role="alert" className="settings-view__row-message">{error}</p>}
    <div className="pet-settings__editor">
      <div className="pet-settings__preview">
        <div className="pet-settings__stage">
          {settings && <PetSprite settings={settings} row={row} replay={replay}
            onError={() => setError("펫 그림을 열 수 없어요. ZIP을 다시 가져와 주세요.")} />}
        </div>
        <span>{current?.name} · {motions[row].name}</span>
        <Button size="sm" variant="quiet" onClick={() => setReplay(n => n + 1)}>다시 재생</Button>
      </div>
      <div className="pet-settings__controls">
        <SettingsRow name="바탕화면에 표시" status="펫을 끌어 위치를 바꿀 수 있어요." control={
          <Switch aria-label="바탕화면에 표시" disabled={disabled} checked={settings?.enabled ?? false}
            onChange={e => update({ enabled: e.target.checked })} />} />
        <SettingsRow name="펫 선택" control={
          <Select label="펫 선택" value={settings?.petId ?? ""} disabled={disabled} onChange={e => {
            if (e.target.value === kimPine.id && row === 4) setRow(WORKING);
            update({ petId: e.target.value });
          }}>
            {pets.map(p => <option key={p.id} value={p.id}>{p.name}</option>)}
          </Select>} />
        <SettingsRow name="표시 크기" control={
          <Select label="표시 크기" value={settings?.size ?? 192} disabled={disabled} onChange={e => update({ size: Number(e.target.value) })}>
            {[96, 144, 192, 240, 288].map(width => <option key={width} value={width}>{width / 192 * 100}%</option>)}
          </Select>} />
        <SettingsRow name="펫 추가" status={over ? "여기에 놓으세요" : "펫 ZIP을 이 영역에 끌어 놓아도 돼요."} control={
          <Button size="sm" disabled={disabled} onClick={() => void run(() => importPet())}>ZIP 가져오기</Button>} />
        {(delayed || notice) && <p className="settings-view__row-message" role="status">{delayed ? "처리 중…" : notice}</p>}
      </div>
    </div>
    <SettingsGroup title="동작별 재생">
      <SettingsRow name="미리 볼 동작" status={row === WORKING && current?.id === kimPine.id ? "작업 중에는 스네어를 두드려요." : undefined} control={
        <Select label="미리 볼 동작" value={row} onChange={e => setRow(Number(e.target.value))}>
          {motions.map((m, index) => index === 4 && current?.id === kimPine.id ? null : <option key={index} value={index}>{m.name}</option>)}
        </Select>} />
      <SettingsRow name="재생 속도" control={
        <Select label="재생 속도" disabled={disabled} value={motion?.speed ?? 100}
          onChange={e => update({ motions: { [row]: { ...motion!, speed: Number(e.target.value) } } })}>
          {[50, 75, 100, 125, 150, 200].map(percent => <option key={percent} value={percent}>{percent / 100}배</option>)}
        </Select>} />
      <SettingsRow name="반복 재생" status={motion?.repeat ? "상태가 바뀔 때까지 반복해요." : "한 번 재생하고 마지막 자세를 유지해요."} control={
        <Switch aria-label="반복 재생" disabled={disabled} checked={motion?.repeat ?? true}
          onChange={e => update({ motions: { [row]: { ...motion!, repeat: e.target.checked } } })} />} />
    </SettingsGroup>
    <SettingsGroup title="작업 연동">
      <SettingsRow name="Lakomics" status="상태 창에서 ‘진행 중’으로 표시되는 작업에 반응해요." control={
        <Switch aria-label="Lakomics 작업 연동" checked={settings?.followLakomics ?? false} disabled={disabled}
          onChange={e => update({ followLakomics: e.target.checked })} />} />
    </SettingsGroup>
  </div>;
}
