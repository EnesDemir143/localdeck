import { useEffect, useState } from "react";
import { Skeleton } from "@/components/ui/skeleton";
import { describeError } from "@/lib/errors";
import { getTunnelQr } from "@/lib/tauri";

/** One address as a QR code, black on white in both themes so that cameras can read it. */
export function TunnelQr({ tunnelId, routeIndex, url }: { tunnelId: string; routeIndex: number; url: string }) {
  const [image, setImage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    setImage(null);
    setError(null);
    getTunnelQr(tunnelId, routeIndex).then(
      (data) => {
        if (!cancelled) setImage(data);
      },
      (failure: unknown) => {
        if (!cancelled) setError(describeError(failure).message);
      },
    );
    return () => {
      cancelled = true;
    };
    // `url`: the same route can get another address.
  }, [tunnelId, routeIndex, url]);

  if (error !== null) {
    return (
      <p role="alert" className="text-xs text-destructive">
        Couldn't make the QR code: {error}
      </p>
    );
  }
  if (image === null) return <Skeleton className="size-44 rounded-lg" />;
  return <img src={image} alt={`QR code for ${url}`} className="size-44 rounded-lg bg-white p-3" />;
}
