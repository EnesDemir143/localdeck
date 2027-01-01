import { useIconStore } from "@/stores/icon-store";
import { useRemoteStore } from "@/stores/remote-store";
import { useRuntimeStore } from "@/stores/runtime-store";
import { useUiStore } from "@/stores/ui-store";
import { useUpdateStore } from "@/stores/update-store";

/** Put every Zustand store back to its initial state. */
export function resetStores(): void {
  useIconStore.setState(useIconStore.getInitialState(), true);
  useRemoteStore.setState(useRemoteStore.getInitialState(), true);
  useRuntimeStore.setState(useRuntimeStore.getInitialState(), true);
  useUiStore.setState(useUiStore.getInitialState(), true);
  useUpdateStore.setState(useUpdateStore.getInitialState(), true);
}
