import { create } from "zustand";

/** Global Ports screen quick filter. `assigned` = owned/shared by a project; `unassigned` = unassigned or ambiguous. */
export type PortsFilter = "all" | "http" | "assigned" | "unassigned";

/** Activity screen kind filter. */
export type ActivityGroup = "all" | "lifecycle" | "ports" | "problems";

/** Frontend-only state. Nothing here comes from (or goes back into) the runtime snapshot. */
export interface UiState {
  searchQuery: string;
  paletteOpen: boolean;
  /** Project ids whose raw-process diagnostics section is expanded. */
  expandedDiagnostics: Readonly<Record<number, true>>;
  portsSearch: string;
  portsFilter: PortsFilter;
  selectedPortId: string | null;
  /** Activity screen project filter (`null` = every project) and kind group. */
  activityProjectId: number | null;
  activityGroup: ActivityGroup;

  setSearchQuery: (query: string) => void;
  setPaletteOpen: (open: boolean) => void;
  togglePalette: () => void;
  setDiagnosticsExpanded: (projectId: number, expanded: boolean) => void;
  setPortsSearch: (query: string) => void;
  setPortsFilter: (filter: PortsFilter) => void;
  selectPort: (portId: string | null) => void;
  setActivityProjectId: (projectId: number | null) => void;
  setActivityGroup: (group: ActivityGroup) => void;
}

export const useUiStore = create<UiState>()((set) => ({
  searchQuery: "",
  paletteOpen: false,
  expandedDiagnostics: {},
  portsSearch: "",
  portsFilter: "all",
  selectedPortId: null,
  activityProjectId: null,
  activityGroup: "all",

  setSearchQuery: (searchQuery) => set({ searchQuery }),
  setPaletteOpen: (paletteOpen) => set({ paletteOpen }),
  togglePalette: () => set((state) => ({ paletteOpen: !state.paletteOpen })),
  setDiagnosticsExpanded: (projectId, expanded) =>
    set((state) => {
      const next = { ...state.expandedDiagnostics };
      if (expanded) next[projectId] = true;
      else delete next[projectId];
      return { expandedDiagnostics: next };
    }),
  setPortsSearch: (portsSearch) => set({ portsSearch }),
  setPortsFilter: (portsFilter) => set({ portsFilter }),
  selectPort: (selectedPortId) => set({ selectedPortId }),
  setActivityProjectId: (activityProjectId) => set({ activityProjectId }),
  setActivityGroup: (activityGroup) => set({ activityGroup }),
}));

/** Per-project selector: only re-renders when that project's flag flips. */
export const selectDiagnosticsExpanded =
  (projectId: number) =>
  (state: UiState): boolean =>
    state.expandedDiagnostics[projectId] === true;
