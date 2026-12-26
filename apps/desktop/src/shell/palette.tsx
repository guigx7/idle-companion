import { useQuery } from "@tanstack/react-query";
import { Command } from "cmdk";
import { Moon, Search, Sun } from "lucide-react";
import { Dialog } from "radix-ui";
import { type ReactNode, useDeferredValue, useState } from "react";
import type { NavEntry } from "@/games/registry";
import { api, errorText } from "@/lib/api";
import { useTheme } from "@/lib/theme";
import { useUi } from "@/lib/store";
import { ICONS } from "./app";
import { EntityPicture, KIND } from "./knowledge";

const MAX_HITS = 8;

/** Keyboard access to every screen and to the local knowledge base. */
export function Palette({ open, onClose, nav }: { open: boolean; onClose: () => void; nav: NavEntry[] }) {
  const { go, gameId, notify } = useUi();
  const setTheme = useTheme((s) => s.setTheme);
  const [text, setText] = useState("");
  const query = useDeferredValue(text.trim());
  const hits = useQuery({
    queryKey: ["knowledge", gameId, "search", query],
    queryFn: () => api.ask({ command: "searchKnowledge", gameId: gameId!, query }),
    enabled: open && gameId !== null && query.length >= 2,
  });
  const run = (action: () => void) => () => { onClose(); setText(""); action(); };
  const item = (value: string, icon: ReactNode, label: string, action: () => void, hint?: string) => (
    <Command.Item key={value} value={value} onSelect={run(action)} className="flex h-11 cursor-pointer items-center gap-3 rounded-lg px-3 data-[selected=true]:bg-inset [&_svg]:size-4 [&_svg]:text-soft">
      <span className="grid w-6 shrink-0 place-items-center">{icon}</span>
      <span className="truncate">{label}</span>
      {hint && <span className="ml-auto text-[13px] text-mute">{hint}</span>}
    </Command.Item>
  );
  const group = "[&_[cmdk-group-heading]]:px-3 [&_[cmdk-group-heading]]:pt-3 [&_[cmdk-group-heading]]:pb-1.5 [&_[cmdk-group-heading]]:text-[13px] [&_[cmdk-group-heading]]:text-mute";
  const matching = query.length >= 2 ? (hits.data ?? []).slice(0, MAX_HITS) : [];
  return (
    <Dialog.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 animate-fade bg-black/30 dark:bg-black/60" />
        <Dialog.Content aria-describedby={undefined} className="fixed inset-x-0 top-[14vh] z-50 mx-auto w-[min(600px,92vw)] animate-pop overflow-hidden rounded-xl border border-line bg-card shadow-float">
          <Dialog.Title className="sr-only">Buscar</Dialog.Title>
          <Command loop label="Buscar" filter={(value, search) => (value.startsWith("wiki:") || value.toLowerCase().includes(search.toLowerCase()) ? 1 : 0)}>
            <div className="flex items-center gap-3 border-b border-line px-4.5">
              <Search className="size-4 text-mute" />
              <Command.Input autoFocus value={text} onValueChange={setText} placeholder="Ir para uma tela ou buscar item, zona, campeão" className="h-13 w-full bg-transparent text-[15px] outline-none placeholder:text-mute" />
            </div>
            <Command.List className="scroll-thin max-h-[420px] overflow-y-auto p-2">
              <Command.Empty className="py-10 text-center text-soft">{hits.isFetching ? "Buscando" : "Nada encontrado."}</Command.Empty>
              <Command.Group heading="Telas" className={group}>
                {nav.map((e) => { const Icon = ICONS[e.id]!; return item(e.label, <Icon />, e.label, () => go(e.id)); })}
              </Command.Group>
              {matching.length > 0 && (
                <Command.Group heading="Na wiki do jogo" className={group}>
                  {matching.map((h) => item(`wiki:${h.kind}:${h.id}`, <EntityPicture kind={h.kind} id={h.id} size={24} />, h.name, () => void api.openSite(h.url).catch((e: unknown) => notify(errorText(e), true)), KIND[h.kind]))}
                </Command.Group>
              )}
              <Command.Group heading="Aparência" className={group}>
                {item("Tema claro", <Sun />, "Tema claro", () => setTheme("light"))}
                {item("Tema escuro", <Moon />, "Tema escuro", () => setTheme("dark"))}
              </Command.Group>
            </Command.List>
          </Command>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
