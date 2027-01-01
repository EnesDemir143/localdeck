import { Container, Folder } from "lucide-react";
import { cn } from "@/lib/utils";
import type { RemoteProject } from "@/types";

/** Stands where a local project has its own icon: that is in files LocalDeck doesn't read on a server. */
export function RemoteIcon({ project, className }: { project: RemoteProject; className: string }) {
  const Icon = project.rootPath === null ? Container : Folder;
  return (
    <span
      aria-hidden
      className={cn("inline-grid shrink-0 place-items-center rounded-[22%] bg-secondary text-muted-foreground", className)}
    >
      <Icon className="size-[55%]" />
    </span>
  );
}
