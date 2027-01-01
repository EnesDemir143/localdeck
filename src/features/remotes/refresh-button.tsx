import { RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useRemoteStore } from "@/stores/remote-store";

export function RefreshButton({ remoteId }: { remoteId: number }) {
  const asked = useRemoteStore((state) => state.views[remoteId]?.asked ?? false);
  const askRefresh = useRemoteStore((state) => state.askRefresh);
  return (
    <Button type="button" variant="outline" size="sm" disabled={asked} onClick={() => askRefresh(remoteId)}>
      <RefreshCw aria-hidden />
      {asked ? "Refreshing…" : "Refresh"}
    </Button>
  );
}
