/** Every sidebar row, a project or a place. The current one is filled with the accent, as macOS sidebars do. */
export const ITEM =
  "group/item flex h-7.5 items-center gap-2 rounded-md px-2 text-sm outline-none hover:bg-accent focus-visible:ring-1 focus-visible:ring-ring/60 aria-[current=page]:bg-primary aria-[current=page]:text-primary-foreground";

/** Colours inside a row give way to white on the accent. */
export const ON_ACCENT = "group-aria-[current=page]/item:text-primary-foreground";
