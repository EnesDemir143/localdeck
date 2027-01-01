import { Copy, ExternalLink, Square } from "lucide-react";
import { copyAddress, openAddress, stop, stopConfirmation } from "@/features/tunnels/tunnel-actions";
import { isLive, PROVIDER_LABEL, stripScheme, tunnelTitle } from "@/features/tunnels/tunnel-model";
import { remoteName } from "@/features/remotes/remote-model";
import type { Remote, Tunnel } from "@/types";
import type { PaletteItem } from "./palette-items";

/** Open and copy for every address of the live tunnels, and stop for each of them. */
export function tunnelItems(tunnels: readonly Tunnel[], remotes: readonly Remote[]): PaletteItem[] {
  return tunnels.filter(isLive).flatMap((tunnel) => {
    // `:3000` alone would be read as a port of this machine.
    const remote = remotes.find(({ id }) => id === tunnel.remoteId);
    const title = remote ? `${tunnelTitle(tunnel)} on ${remoteName(remote)}` : tunnelTitle(tunnel);
    const common = { group: "tunnels", extra: PROVIDER_LABEL[tunnel.provider].toLowerCase() } as const;
    const items = tunnel.routes.flatMap(({ url, localPort }, index): PaletteItem[] => {
      const address = { ...common, meta: title, portNumber: localPort ?? undefined };
      return [
        {
          ...address,
          id: `tunnel-open:${tunnel.id}:${index}`,
          label: `Open ${stripScheme(url)}`,
          icon: ExternalLink,
          run: () => openAddress(tunnel, index),
        },
        {
          ...address,
          id: `tunnel-copy:${tunnel.id}:${index}`,
          label: `Copy ${stripScheme(url)}`,
          icon: Copy,
          run: () => copyAddress(url),
        },
      ];
    });
    if (tunnel.canStop && tunnel.status !== "stopping") {
      items.push({
        ...common,
        id: `tunnel-stop:${tunnel.id}`,
        label: `Stop tunnel ${title}`,
        portNumber: tunnel.localPort ?? undefined,
        icon: Square,
        confirm: stopConfirmation(tunnel),
        run: () => stop(tunnel),
      });
    }
    return items;
  });
}
