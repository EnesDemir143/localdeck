import type { StackTag, TunnelOverview, TunnelProvider, TunnelReach } from "@/types";

/** What a port can be shared with; named tunnels are set up elsewhere. */
export type ShareProvider = Exclude<TunnelProvider, "cloudflareNamed">;
export type ShareTool = "cloudflared" | "tailscale";

export const SHARE_TOOLS: ReadonlyArray<{
  tool: ShareTool;
  name: string;
  providers: ReadonlyArray<{ provider: ShareProvider; description: string }>;
}> = [
  {
    tool: "cloudflared",
    name: "cloudflared",
    providers: [
      { provider: "cloudflareQuick", description: "A random trycloudflare.com address. Needs no account." },
    ],
  },
  {
    tool: "tailscale",
    name: "Tailscale",
    providers: [
      { provider: "tailscaleServe", description: "An HTTPS address for the devices in your tailnet." },
      { provider: "tailscaleFunnel", description: "An address at your ts.net name that works everywhere." },
    ],
  },
];

export const toolOf = (provider: ShareProvider): ShareTool =>
  provider === "cloudflareQuick" ? "cloudflared" : "tailscale";

export function reachOf(provider: ShareProvider, inviteOnly: boolean): TunnelReach {
  if (provider === "tailscaleServe") return "tailnet";
  return provider === "cloudflareQuick" && inviteOnly ? "invited" : "public";
}

export const CONSEQUENCE: Record<TunnelReach, { text: string; action: string }> = {
  public: {
    text: "Anyone with the link can reach this server while the tunnel is active.",
    action: "Share publicly",
  },
  invited: {
    text: "Only people who confirm an invited email address can reach this server while the tunnel is active.",
    action: "Share with invited emails",
  },
  tailnet: {
    text: "Devices in your tailnet can reach this server while the tunnel is active.",
    action: "Share on tailnet",
  },
  access: {
    text: "Only people you allow in Cloudflare Access can reach this server while the tunnel is active.",
    action: "Share with allowed people",
  },
  thisDevice: {
    text: "Only this device can reach it while the connection is open.",
    action: "Open on this device",
  },
};

/** The provider used last; kept until LocalDeck quits. */
export const lastShare: { provider: ShareProvider | null } = { provider: null };

/** Most private first. Funnel is missing: it needs the same tool as Serve. */
const BY_PRIVACY: readonly ShareProvider[] = ["tailscaleServe", "cloudflareQuick"];

/** The provider to start with, or `null` while a better one may still turn out to be ready. */
export function preselect(overview: TunnelOverview | null): ShareProvider | null {
  for (const provider of lastShare.provider ? [lastShare.provider, ...BY_PRIVACY] : BY_PRIVACY) {
    const state = overview?.[toolOf(provider)].state ?? "unknown";
    if (state === "unknown") return null;
    if (state === "ready") return provider;
  }
  return null;
}

/** Stacks whose dev server answers only to host names it knows. */
const HOST_CHECKING_STACKS = new Set(["vite", "astro", "sveltekit", "nuxt", "remix"]);

export const checksHostNames = (stack: readonly StackTag[]): boolean =>
  stack.some(({ id }) => HOST_CHECKING_STACKS.has(id));

/** The first cloudflared whose Quick Tunnels can be limited to email addresses. */
export const INVITES_SINCE = "2026.9.2";

/** An unknown version counts as new enough; an old cloudflared then refuses to start and says why. */
export const supportsInvites = (version: string | null): boolean =>
  version === null || version.localeCompare(INVITES_SINCE, "en", { numeric: true }) >= 0;

/** Addresses separated by commas, spaces or new lines. Whether they are valid is for Rust to say. */
export const parseEmails = (text: string): string[] => [...new Set(text.split(/[\s,]+/).filter(Boolean))];
