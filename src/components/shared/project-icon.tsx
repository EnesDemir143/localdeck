import { Folder } from "lucide-react";
import { useEffect, useState } from "react";
import { cn } from "@/lib/utils";
import { useIconStore } from "@/stores/icon-store";

/**
 * A project's own icon, found among its files by the backend, or a plain folder when it has none.
 * Decorative: the name is always next to it. `className` sets the size.
 */
export function ProjectIcon({ projectId, className }: { projectId: number; className: string }) {
  const icon = useIconStore((state) => state.icons[projectId]);
  const load = useIconStore((state) => state.load);
  const [broken, setBroken] = useState(false);
  useEffect(() => load(projectId), [load, projectId]);

  if (icon && !broken) {
    return (
      <img
        src={icon}
        alt=""
        draggable={false}
        className={cn("shrink-0 rounded-[22%] object-contain", className)}
        onError={() => setBroken(true)}
      />
    );
  }
  return (
    <span
      aria-hidden
      className={cn(
        "inline-grid shrink-0 place-items-center rounded-[22%] bg-secondary text-muted-foreground",
        className,
      )}
    >
      <Folder className="size-[55%]" />
    </span>
  );
}
