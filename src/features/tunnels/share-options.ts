import type { StackTag, TunnelOverview, TunnelProvider, TunnelReach, TunnelToolId } from "@/types";

/** The tools of the machine whose port is shared. */
export type ShareTools = Pick<TunnelOverview, TunnelToolId>;

/** One row of the dialog. */
export interface ShareWay {
  provider: TunnelProvider;
  name: string;
  description: string;
  /** What else to know before choosing it; said once it is chosen. */
  note?: string;
}

/** Ways that can be used, or not, for the same reason. */
export interface ShareGroup {
  /** What they need; `null` for nothing but SSH. */
  tool: TunnelToolId | null;
  /** Why none of them works for this port, whatever the tool says. */
  blocked?: string;
  ways: readonly ShareWay[];
}

export const TOOL_NAME: Record<TunnelToolId, string> = { cloudflared: "cloudflared", tailscale: "Tailscale" };

/** Whom a tool is signed in to. */
export const ACCOUNT_NAME: Record<TunnelToolId, string> = { cloudflared: "Cloudflare", tailscale: "Tailscale" };

export const QUICK_TUNNEL: ShareWay = {
  provider: "cloudflareQuick",
  name: "Cloudflare Quick Tunnel",
  description: "A random trycloudflare.com address. Needs no account.",
};

const OWN_DOMAIN: ShareWay = {
  provider: "cloudflareNamed",
  name: "Your own domain",
  description: "A fixed address through your Cloudflare account.",
  note: "The address stays in your Cloudflare account after you stop.",
};

export const SERVE: ShareWay = {
  provider: "tailscaleServe",
  name: "Tailscale Serve",
  description: "An HTTPS address for the devices in your tailnet.",
};

export const FUNNEL: ShareWay = {
  provider: "tailscaleFunnel",
  name: "Tailscale Funnel",
  description: "An address at your ts.net name that works everywhere.",
};

/** What a port of this machine can be shared with. */
export const LOCAL_GROUPS: readonly ShareGroup[] = [
  { tool: "cloudflared", ways: [QUICK_TUNNEL, OWN_DOMAIN] },
  { tool: "tailscale", ways: [SERVE, FUNNEL] },
];

const toolOf = (provider: TunnelProvider): TunnelToolId | null => {
  if (provider === "sshForward") return null;
  return provider === "cloudflareQuick" || provider === "cloudflareNamed" ? "cloudflared" : "tailscale";
};

/** Whether the tool behind a way can be used right now. An own domain also needs the account. */
export function isReady(provider: TunnelProvider, tools: ShareTools | null): boolean {
  const name = toolOf(provider);
  if (name === null) return true;
  const tool = tools?.[name];
  return tool?.state === "ready" && (provider !== "cloudflareNamed" || tool.signIn === "notNeeded");
}

/** Who gets in, for the providers that leave a choice. */
export interface Audience {
  /** Quick Tunnels: invited emails only. */
  inviteOnly: boolean;
  /** Own domain: only people allowed in Cloudflare Access. */
  allowedOnly: boolean;
}

export function reachOf(provider: TunnelProvider, { inviteOnly, allowedOnly }: Audience): TunnelReach {
  switch (provider) {
    case "sshForward":
      return "thisDevice";
    case "tailscaleServe":
      return "tailnet";
    case "cloudflareQuick":
      return inviteOnly ? "invited" : "public";
    case "cloudflareNamed":
      return allowedOnly ? "access" : "public";
    case "tailscaleFunnel":
      return "public";
  }
}

const CONSEQUENCE: Record<Exclude<TunnelReach, "thisDevice">, { text: string; action: string }> = {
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
};

/** What sharing leads to, and the button that says so. `device`: `this Mac`. */
export const consequenceOf = (reach: TunnelReach, device: string): { text: string; action: string } =>
  reach === "thisDevice"
    ? { text: `Only ${device} can reach it, until you stop it or quit LocalDeck.`, action: `Open on ${device}` }
    : CONSEQUENCE[reach];

/** The provider used last for this machine; kept until LocalDeck quits. */
export const lastShare: { provider: TunnelProvider | null } = { provider: null };

/** Most private first. Funnel is missing: it needs the same tool as Serve. An own domain needs an address anyway. */
const BY_PRIVACY: readonly TunnelProvider[] = ["tailscaleServe", "cloudflareQuick"];

/** The provider to start with, or `null` while a better one may still turn out to be ready. */
export function preselect(tools: ShareTools | null): TunnelProvider | null {
  for (const provider of lastShare.provider ? [lastShare.provider, ...BY_PRIVACY] : BY_PRIVACY) {
    if (isReady(provider, tools)) return provider;
    const tool = toolOf(provider);
    if (tool !== null && (tools?.[tool].state ?? "unknown") === "unknown") return null;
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
