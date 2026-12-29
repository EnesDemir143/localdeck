import { create } from "zustand";
import { getProjectIcon } from "@/lib/tauri";

interface IconState {
  /** `data:` URLs by project id; `null` = no icon of its own, or not here yet. */
  icons: Readonly<Record<number, string | null>>;
  /** Asks the backend for a project's icon, once per window. */
  load: (projectId: number) => void;
}

export const useIconStore = create<IconState>()((set, get) => ({
  icons: {},
  load: (projectId) => {
    if (projectId in get().icons) return;
    const keep = (icon: string | null) => set((state) => ({ icons: { ...state.icons, [projectId]: icon } }));
    keep(null);
    // Icons are decoration: without an answer the project keeps its folder.
    getProjectIcon(projectId).then(keep, () => undefined);
  },
}));
