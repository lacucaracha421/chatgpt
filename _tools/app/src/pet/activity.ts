import { useEffect, useState } from "react";

const channelName = "lakomics.desktop-pet.activity";

// Both desktop windows have the same origin. Only a state is shared, never job
// labels, library paths or progress details. An overlay opened mid-job asks once.
export type PetActivity = "idle" | "working" | "waiting" | "failed";
export function usePublishPetActivity(activity: PetActivity) {
  useEffect(() => {
    if (typeof BroadcastChannel === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
    const channel = new BroadcastChannel(channelName);
    const publish = () => channel.postMessage(activity);
    channel.onmessage = event => { if (event.data === "read") publish(); };
    publish();
    return () => channel.close();
  }, [activity]);
}

export function usePetActivity() {
  const [activity, setActivity] = useState<PetActivity>("idle");
  useEffect(() => {
    if (typeof BroadcastChannel === "undefined") return;
    const channel = new BroadcastChannel(channelName);
    channel.onmessage = event => setActivity(event.data);
    channel.postMessage("read");
    return () => channel.close();
  }, []);
  return activity;
}
