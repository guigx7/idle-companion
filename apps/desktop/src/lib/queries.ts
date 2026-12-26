import type { Goals, Profile, Request } from "@idle-companion/game-contracts";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { api, errorText } from "./api";
import { useUi } from "./store";

/** Advice depends on the clock (stale data, missions), so it is refreshed even without news. */
const ADVICE_REFRESH_MS = 60_000;

export const useGames = () =>
  useQuery({ queryKey: ["games"], queryFn: () => api.ask({ command: "games" }), staleTime: Infinity });

export const useProfiles = () =>
  useQuery({ queryKey: ["profiles"], queryFn: () => api.ask({ command: "profiles" }) });

export function useProfile(): Profile | undefined {
  const { gameId, profileId } = useUi();
  const mine = useProfiles().data?.filter((p) => p.gameId === gameId);
  return mine?.find((p) => p.id === profileId) ?? mine?.[0];
}

export function useView<T>(name: string, params: object = {}, enabled = true) {
  const profileId = useProfile()?.id ?? "";
  return useQuery({
    queryKey: ["player", profileId, name, params],
    queryFn: () => api.ask({ command: "view", profileId, name, params }) as Promise<T>,
    enabled: enabled && profileId !== "",
    refetchInterval: ADVICE_REFRESH_MS,
    placeholderData: (previous) => previous,
  });
}

export function useRecommendations() {
  const profileId = useProfile()?.id ?? "";
  return useQuery({
    queryKey: ["player", profileId, "recommendations"],
    queryFn: () => api.ask({ command: "recommendations", profileId }),
    enabled: profileId !== "",
    refetchInterval: ADVICE_REFRESH_MS,
  });
}

export function useCoverage() {
  const profileId = useProfile()?.id ?? "";
  return useQuery({
    queryKey: ["player", profileId, "coverage"],
    queryFn: () => api.ask({ command: "coverage", profileId }),
    enabled: profileId !== "",
  });
}

export function useKnowledge() {
  const gameId = useUi((s) => s.gameId) ?? "";
  return useQuery({
    queryKey: ["knowledge", gameId],
    queryFn: () => api.ask({ command: "knowledge", gameId }),
    enabled: gameId !== "",
  });
}

export const useBridge = () => useQuery({ queryKey: ["bridge"], queryFn: api.bridgeStatus, retry: false });

/** Runs an action, refreshes everything it may have changed and reports the outcome. */
export function useAction<A = void, R = unknown>(action: (input: A) => Promise<R>, success?: string | ((result: R) => string)) {
  const client = useQueryClient();
  const notify = useUi((s) => s.notify);
  return useMutation({
    mutationFn: action,
    onSuccess: (result) => {
      void client.invalidateQueries();
      if (success) notify(typeof success === "string" ? success : success(result));
    },
    onError: (error) => notify(errorText(error), true),
  });
}

export const useRequest = <C extends Request["command"]>(success?: string) =>
  useAction((request: Extract<Request, { command: C }>) => api.ask(request), success);

export function useGoals() {
  const profile = useProfile();
  const save = useRequest<"setGoals">();
  return {
    goals: profile?.goals,
    update: (changes: Partial<Goals>) => {
      if (profile) {
        save.mutate({ command: "setGoals", profileId: profile.id, goals: { ...profile.goals, ...changes } });
      }
    },
  };
}

/** Re-renders relative times. */
export function useNow(everyMs = 15_000): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), everyMs);
    return () => clearInterval(timer);
  }, [everyMs]);
  return now;
}
