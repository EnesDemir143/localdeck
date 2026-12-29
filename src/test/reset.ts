import { useIconStore } from "@/stores/icon-store";
import { useRuntimeStore } from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";

/** Put every Zustand store back to its initial state. */
export function resetStores(): void {
  useIconStore.setState(useIconStore.getInitialState(), true);
  useRuntimeStore.setState(useRuntimeStore.getInitialState(), true);
  useUiStore.setState(useUiStore.getInitialState(), true);
}
