import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { resizeTrayPanel } from "@/lib/tauri";

/** The native panel is exactly as tall as its content, also while it is still hidden. */
export function usePanelHeight(): RefObject<HTMLDivElement | null> {
  const content = useRef<HTMLDivElement>(null);
  const reported = useRef(0);
  useLayoutEffect(() => {
    const height = content.current?.offsetHeight ?? 0;
    if (height === 0 || height === reported.current) return;
    reported.current = height;
    // Not worth a message: the list still scrolls inside the previous height.
    resizeTrayPanel(height).catch(() => undefined);
  });
  return content;
}

/**
 * Whether the pointer moved since this was last set to `false`. When the panel opens again, WebKit
 * still hovers what was under the pointer when it closed; a repeated position doesn't count.
 */
export function usePointerMoved() {
  const [moved, setMoved] = useState(false);
  const last = useRef<readonly [x: number, y: number] | null>(null);
  useEffect(() => {
    const onPointerMove = ({ screenX, screenY }: PointerEvent) => {
      if (last.current?.[0] === screenX && last.current[1] === screenY) return;
      last.current = [screenX, screenY];
      setMoved(true);
    };
    window.addEventListener("pointermove", onPointerMove);
    return () => window.removeEventListener("pointermove", onPointerMove);
  }, []);
  return [moved, setMoved] as const;
}
