import { create } from "zustand";
import { getUpdateStatus } from "@/lib/tauri";
import type { UpdateStatus } from "@/types";

export interface UpdateState {
  /** What the backend last said about new versions; `null` until it has said something. */
  status: UpdateStatus | null;
  setStatus: (status: UpdateStatus) => void;
  /** Never rejects: updates are an extra, and the app works without them. */
  load: () => Promise<void>;
}

export const useUpdateStore = create<UpdateState>()((set, get) => ({
  status: null,
  setStatus: (status) => set({ status }),
  load: async () => {
    const before = get().status;
    try {
      const status = await getUpdateStatus();
      // An event that came in the meantime is newer.
      if (get().status === before) set({ status });
    } catch {
      // Settings still shows the version, and a check by hand asks again.
    }
  },
}));
