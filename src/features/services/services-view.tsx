import { Search, Server } from "lucide-react";
import { useMemo, useState, type ReactNode } from "react";
import { EmptyState, PageHeader, SectionHeader } from "@/components/shared";
import { SearchField } from "@/components/shared/search-field";
import { Button } from "@/components/ui/button";
import { formatListCount } from "@/lib/format";
import type { PendingAction } from "@/stores/remote-store";
import type { ContainerInfo, ControlTarget, HostCapabilities, ServiceUnit } from "@/types";
import { Limits } from "./limits";
import { ServiceList, type ServiceActions } from "./service-list";
import { describeService, GROUPS, limitsOf, matchesService, type ServiceEntry } from "./service-model";

export const unitEntry = (source: ServiceUnit, project?: ServiceEntry["project"]): ServiceEntry => ({
  kind: "unit",
  source,
  project,
});

export const containerEntry = (source: ContainerInfo, project?: ServiceEntry["project"]): ServiceEntry => ({
  kind: "container",
  source,
  project,
});

/** The Services page of one machine: what needs a look first, then what runs, then what rests. */
export function ServicesView({
  entries,
  capabilities,
  pendingOf,
  actions,
  refresh,
}: {
  entries: readonly ServiceEntry[];
  capabilities: HostCapabilities;
  pendingOf: (target: ControlTarget) => PendingAction | undefined;
  actions: ServiceActions;
  /** The page's button that reads the machine again. */
  refresh: ReactNode;
}) {
  const [search, setSearch] = useState("");
  const visible = useMemo(() => entries.filter((entry) => matchesService(entry, search)), [entries, search]);
  const limits = limitsOf(capabilities);

  return (
    <section className="flex flex-col gap-4">
      <PageHeader
        title="Services"
        count={`${formatListCount(visible.length, entries.length, "service")} on ${actions.where}`}
        actions={
          <>
            <SearchField
              label="Search services"
              placeholder="Name, project, image…"
              value={search}
              onChange={setSearch}
            />
            {refresh}
          </>
        }
      />
      {entries.length === 0 && (
        <EmptyState
          icon={Server}
          title="No services found"
          description={`LocalDeck found no systemd service or container to show on ${actions.where}.`}
        />
      )}
      {entries.length > 0 && visible.length === 0 && (
        <EmptyState
          icon={Search}
          title="No services match"
          action={
            <Button variant="outline" size="sm" onClick={() => setSearch("")}>
              Show all services
            </Button>
          }
        />
      )}
      {GROUPS.map(({ group, title }) => {
        const members = visible.filter((entry) => describeService(entry).group === group);
        if (members.length === 0) return null;
        return (
          <section key={group} aria-label={title} className="space-y-2">
            <SectionHeader title={title} count={members.length} />
            <ServiceList label={`${title} services`} entries={members} pendingOf={pendingOf} actions={actions} />
          </section>
        );
      })}
      <Limits label="What is limited here" limits={limits} where={actions.where} />
    </section>
  );
}
