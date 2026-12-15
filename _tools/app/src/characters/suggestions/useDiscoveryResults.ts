import { useEffect, useMemo, useRef, useState } from "react";
import { commandErrorMessage } from "../../library/errorMessage";
import { discoveryApi, type IgnoredTag } from "./client";
import { pair, unify, type Inbox, type Result } from "./unifiedDiscovery";

// Keep the first batch usable while person and name comparisons are running.
// The tab stays mounted when hidden, so only its first visit starts a scan.
export function useDiscoveryResults(active: boolean, ignored: IgnoredTag[], report: (message: string) => void) {
  const [started, setStarted] = useState(active);
  const [round, setRound] = useState(0);
  const [reading, setReading] = useState(false);
  const [inbox, setInbox] = useState<Inbox>();
  const [scan, setScan] = useState<Result>({ groups: [] });
  const previousIgnored = useRef(ignored);

  useEffect(() => { if (active) setStarted(true); }, [active]);
  useEffect(() => {
    if (!started) return;
    let live = true;
    const timer = setTimeout(async () => {
      setReading(true);
      report("");
      try {
        const fast = await discoveryApi.inbox();
        if (!live) return;
        setInbox(fast);
        let found: Result;
        try {
          found = await discoveryApi.scan(true);
        } catch {
          if (!live) return;
          found = await discoveryApi.scan(false);
          if (live) report("이름 비교를 마치지 못해 태그와 외형으로 찾은 제안만 보여요.");
        }
        if (live) setScan(found);
      } catch (reason) {
        if (live) report(commandErrorMessage(reason, "제안을 모두 불러오지 못했어요."));
      } finally {
        if (live) setReading(false);
      }
    }, 0);
    return () => { live = false; clearTimeout(timer); };
  }, [started, round, report]);

  // Restoring a hidden tag can reveal seeds omitted from the original query.
  useEffect(() => {
    const restored = previousIgnored.current.some(old => !ignored.some(i => i.tag === old.tag));
    previousIgnored.current = ignored;
    if (!restored || !inbox) return;
    let live = true;
    void discoveryApi.inbox().then(value => { if (live) setInbox(value); },
      reason => { if (live) report(commandErrorMessage(reason, "되돌린 제안을 불러오지 못했어요.")); });
    return () => { live = false; };
  }, [ignored, inbox, report]);

  const decisions = useMemo(() => new Set(inbox?.decided.map(([a, t]) => pair(a, t))), [inbox]);
  const all = useMemo(() => inbox ? unify(inbox, scan, decisions) : [], [inbox, scan, decisions]);
  function restart() {
    setScan({ groups: [] });
    setInbox(undefined);
    setRound(r => r + 1);
  }
  return { all, decisions, loaded: !!inbox, targets: scan.targets ?? inbox?.targets, skipped: scan.skipped, reading, restart };
}
