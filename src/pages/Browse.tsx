import { useEffect, useMemo, useRef, useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useInfiniteQuery } from "@tanstack/react-query";
import {
  Compass,
  Download,
  Heart,
  Loader2,
  Package,
  Search,
  Settings2,
  SlidersHorizontal,
  UserRound,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { PageHeader } from "@/components/common/PageHeader";
import { EmptyState } from "@/components/common/EmptyState";
import { api } from "@/lib/api";
import { formatCompact } from "@/lib/format";
import { toggleFavorite, useFavorites } from "@/lib/favorites";
import { cn } from "@/lib/utils";
import {
  rememberSharedElement,
  runSharedTransition,
  sharedElementName,
} from "@/lib/viewTransition";
import { useAppStore } from "@/stores/app";
import type { ProjectSummary, SearchQuery } from "@/types";

const SOURCES = ["all", "modrinth", "curseforge"] as const;
const TYPES = ["mod", "modpack", "resourcepack", "shader", "datapack"] as const;
const SORTS = ["relevance", "downloads", "follows", "newest", "updated"] as const;
const LOADERS = ["", "fabric", "quilt", "forge", "neoforge"] as const;

const FILTERS_KEY = "lunex.browse.filters";
const INSTANCE_KEY = "lunex.browse.instance";
const SCROLL_KEY = "lunex.browse.scroll";
const CACHE_KEY = "lunex.browse.cache";
const CACHE_TTL_MS = 24 * 60 * 60 * 1000;

interface CatalogCache {
  key: string;
  total: number;
  hits: ProjectSummary[];
  at: number;
}

function readCatalogCache(key: string): CatalogCache | null {
  try {
    const raw = localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as CatalogCache;
    if (!parsed || parsed.key !== key || !Array.isArray(parsed.hits)) return null;
    if (Date.now() - (parsed.at ?? 0) > CACHE_TTL_MS) return null;
    return parsed;
  } catch {
    return null;
  }
}

function writeCatalogCache(cache: CatalogCache) {
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(cache));
  } catch {
  }
}

interface BrowseForm {
  q: string;
  source: string;
  type: string;
  gameVersion: string;
  loader: string;
  category: string;
  sort: string;
}

function pick<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return typeof value === "string" && (allowed as readonly string[]).includes(value)
    ? (value as T)
    : fallback;
}

function readSavedFilters(): Partial<BrowseForm> {
  try {
    const raw = localStorage.getItem(FILTERS_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    return {
      q: typeof parsed.q === "string" ? parsed.q : "",
      source: pick(parsed.source, SOURCES, "all"),
      type: pick(parsed.type, TYPES, "mod"),
      gameVersion: typeof parsed.gameVersion === "string" ? parsed.gameVersion : "",
      loader: pick(parsed.loader, LOADERS, ""),
      category: typeof parsed.category === "string" ? parsed.category : "",
      sort: pick(parsed.sort, SORTS, "relevance"),
    };
  } catch {
    return {};
  }
}


function ProjectCard({
  project,
  instanceId,
  onNavigate,
}: {
  project: ProjectSummary;
  instanceId?: string | null;
  onNavigate?: () => void;
}) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const favorites = useFavorites();
  const saved = favorites.some(
    (item) => item.source === project.source && item.id === project.id,
  );
  const to = `/browse/${project.source}/${encodeURIComponent(project.id)}${
    instanceId ? `?instance=${encodeURIComponent(instanceId)}` : ""
  }`;
  return (
    <Link
      to={to}
      onClick={(event) => {
        onNavigate?.();
        rememberSharedElement(project.source, project.id);
        if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        runSharedTransition(() => navigate(to));
      }}
      className="group md3-lift flex gap-3 rounded-[24px] bg-card p-3.5 hover:bg-surface-high"
    >
      <div
        className="flex h-14 w-14 shrink-0 items-center justify-center overflow-hidden rounded-2xl bg-muted"
        style={{ viewTransitionName: sharedElementName(project.source, project.id) }}
      >
        {project.iconUrl ? (
          <img
            src={project.iconUrl}
            alt={project.name}
            className="h-full w-full object-cover"
            loading="lazy"
          />
        ) : (
          <Compass className="h-5 w-5 text-muted-foreground" />
        )}
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex items-start gap-2">
          <p className="truncate text-sm font-extrabold group-hover:text-primary">
            {project.name}
          </p>
          <button
            type="button"
            aria-label={t(saved ? "favorites.remove" : "favorites.add")}
            title={t(saved ? "favorites.remove" : "favorites.add")}
            onClick={(event) => {
              event.preventDefault();
              event.stopPropagation();
              toggleFavorite(project);
            }}
            className={cn(
              "ml-auto shrink-0 rounded-md p-1 transition-colors",
              saved
                ? "text-rose-500 hover:bg-rose-500/10"
                : "text-muted-foreground/60 hover:bg-accent hover:text-foreground",
            )}
          >
            <Heart className={cn("h-3.5 w-3.5", saved && "fill-current")} />
          </button>
          <Badge variant="outline" className="shrink-0 text-[10px]">
            {project.source === "curseforge" ? "CurseForge" : "Modrinth"}
          </Badge>
        </div>
        <p className="mt-0.5 line-clamp-2 text-xs text-muted-foreground">
          {project.summary}
        </p>
        <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-muted-foreground">
          <span className="flex items-center gap-1">
            <UserRound className="h-3 w-3" />
            {project.author}
          </span>
          <span className="flex items-center gap-1">
            <Download className="h-3 w-3" />
            {formatCompact(project.downloads)}
          </span>
          {project.categories.slice(0, 2).map((category) => (
            <Badge key={category} variant="secondary" className="px-1.5 py-0 text-[10px]">
              {category}
            </Badge>
          ))}
        </div>
      </div>
    </Link>
  );
}

export default function Browse() {
  const { t } = useTranslation();
  const [searchParams] = useSearchParams();
  const instanceParam = searchParams.get("instance");
  const settings = useAppStore((state) => state.settings);
  const instances = useAppStore((state) => state.instances);
  const selectedInstanceId = useAppStore((state) => state.selectedInstanceId);

  const [targetInstance, setTargetInstance] = useState<string>(() => {
    if (instanceParam) return instanceParam;
    try {
      const saved = localStorage.getItem(INSTANCE_KEY);
      if (saved) return saved;
    } catch {
    }
    return selectedInstanceId ?? "";
  });

  useEffect(() => {
    if (instances.length === 0) {
      if (targetInstance) setTargetInstance("");
      return;
    }
    if (instances.some((item) => item.id === targetInstance)) return;
    const fallback =
      instances.find((item) => item.id === selectedInstanceId)?.id ??
      instances[0].id;
    setTargetInstance(fallback);
  }, [instances, selectedInstanceId, targetInstance]);

  useEffect(() => {
    if (!targetInstance) return;
    try {
      localStorage.setItem(INSTANCE_KEY, targetInstance);
    } catch {
    }
  }, [targetInstance]);

  useEffect(() => {
    let raw: string | null = null;
    try {
      raw = sessionStorage.getItem(SCROLL_KEY);
    } catch {
      return;
    }
    if (raw === null) return;
    const top = Number(raw) || 0;
    try {
      sessionStorage.removeItem(SCROLL_KEY);
      sessionStorage.setItem("lunex:skip-scroll-reset", "1");
    } catch {
    }
    const main = document.querySelector("main");
    if (!main) return;
    let attempts = 0;
    const tick = () => {
      main.scrollTop = top;
      attempts += 1;
      if (attempts < 40 && Math.abs(main.scrollTop - top) > 4) {
        requestAnimationFrame(tick);
      }
    };
    requestAnimationFrame(tick);
  }, []);

  function rememberScroll() {
    try {
      const main = document.querySelector("main");
      sessionStorage.setItem(SCROLL_KEY, String(main ? main.scrollTop : 0));
    } catch {
    }
  }

  const [form, setForm] = useState<BrowseForm>(() => {
    const saved = readSavedFilters();
    const fromUrl = searchParams.has("source") || searchParams.has("type");
    return {
      q: searchParams.get("q") ?? (fromUrl ? "" : (saved.q ?? "")),
      source:
        searchParams.get("source") ??
        (fromUrl ? "all" : (saved.source ?? "all")),
      type: searchParams.get("type") ?? (fromUrl ? "mod" : (saved.type ?? "mod")),
      gameVersion:
        searchParams.get("gameVersion") ?? (fromUrl ? "" : (saved.gameVersion ?? "")),
      loader: searchParams.get("loader") ?? (fromUrl ? "" : (saved.loader ?? "")),
      category:
        searchParams.get("category") ?? (fromUrl ? "" : (saved.category ?? "")),
      sort: fromUrl ? "relevance" : (saved.sort ?? "relevance"),
    };
  });
  const [applied, setApplied] = useState(form);
  const [showFilters, setShowFilters] = useState(true);
  const sentinel = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    try {
      localStorage.setItem(
        FILTERS_KEY,
        JSON.stringify({
          q: applied.q,
          source: applied.source,
          type: applied.type,
          gameVersion: applied.gameVersion,
          loader: applied.loader,
          category: applied.category,
          sort: applied.sort,
        }),
      );
    } catch {
    }
  }, [applied]);


  const params: SearchQuery = useMemo(
    () => ({
      query: applied.q.trim(),
      source: applied.source,
      projectType: applied.type,
      gameVersion: applied.gameVersion.trim() || null,
      loader: applied.loader || null,
      category: applied.category.trim() || null,
      sort: applied.sort,
      offset: 0,
      limit: 20,
    }),
    [applied],
  );

  const cacheKey = useMemo(() => JSON.stringify(params), [params]);
  const cached = useMemo(() => readCatalogCache(cacheKey), [cacheKey]);

  const query = useInfiniteQuery({
    queryKey: ["content-search", params],
    initialPageParam: 0,
    queryFn: ({ pageParam }) =>
      api.searchContent({ ...params, offset: pageParam }),
    getNextPageParam: (last) =>
      last.hits.length > 0 && last.offset + last.hits.length < last.total
        ? last.offset + last.hits.length
        : undefined,
    placeholderData: cached
      ? {
          pages: [
            {
              hits: cached.hits,
              total: cached.total,
              offset: 0,
              source: applied.source,
              warning: null,
            },
          ],
          pageParams: [0],
        }
      : undefined,
    staleTime: 60_000,
  });

  useEffect(() => {
    if (!query.data || query.isPlaceholderData) return;
    const first = query.data.pages[0];
    if (!first) return;
    writeCatalogCache({
      key: cacheKey,
      total: first.total,
      hits: query.data.pages.flatMap((page) => page.hits).slice(0, 60),
      at: Date.now(),
    });
  }, [query.data, query.isPlaceholderData, cacheKey]);

  useEffect(() => {
    const node = sentinel.current;
    if (!node) return;
    const observer = new IntersectionObserver((entries) => {
      if (
        entries[0]?.isIntersecting &&
        query.hasNextPage &&
        !query.isFetchingNextPage
      ) {
        void query.fetchNextPage();
      }
    });
    observer.observe(node);
    return () => observer.disconnect();
  }, [query]);

  function apply() {
    setApplied({ ...form });
  }

  function reset() {
    const next = {
      q: "",
      source: "all",
      type: form.type,
      gameVersion: "",
      loader: "",
      category: "",
      sort: "relevance",
    };
    setForm(next);
    setApplied(next);
  }

  const hits = query.data?.pages.flatMap((page) => page.hits) ?? [];
  const total = query.data?.pages[0]?.total ?? 0;
  const warning = query.data?.pages.find((page) => page.warning)?.warning ?? null;
  const cfMissing =
    !!warning ||
    ((applied.source === "curseforge" || applied.source === "all") &&
      !settings?.curseforgeApiKey);

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-4 px-6 pb-10 pt-5">
      <PageHeader
        title={t("browse.title")}
        description={t("browse.subtitle")}
        actions={
          <Button
            variant="outline"
            size="sm"
            onClick={() => setShowFilters((value) => !value)}
          >
            <SlidersHorizontal className="h-4 w-4" />
            {t("browse.filters")}
          </Button>
        }
      />

      <div className="flex flex-wrap items-center gap-2">
        <div className="inline-flex rounded-full bg-surface-high p-1.5">
          {SOURCES.map((source) => (
            <button
              key={source}
              type="button"
              onClick={() => {
                const next = { ...form, source };
                setForm(next);
                setApplied(next);
              }}
              className={cn(
                "rounded-full px-4 py-1.5 text-[13px] font-bold transition-colors",
                form.source === source
                  ? "md3-chip-active bg-secondary text-secondary-foreground"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {t(`browse.source.${source}`)}
            </button>
          ))}
        </div>

        <div className="ml-auto flex items-center gap-2">
          <Select
            value={form.sort}
            onValueChange={(value) => {
              const next = { ...form, sort: value };
              setForm(next);
              setApplied(next);
            }}
          >
            <SelectTrigger className="h-10 w-44 text-[13px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {SORTS.map((sort) => (
                <SelectItem key={sort} value={sort}>
                  {t(`browse.sort.${sort}`)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      </div>

      {instances.length > 0 ? (
        <div className="flex flex-wrap items-center gap-2 rounded-full bg-surface-high/70 px-3 py-2">
          <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-primary-container text-primary-on-container">
            <Package className="h-3.5 w-3.5" />
          </span>
          <span className="text-xs font-extrabold">{t("browse.downloadTo")}</span>
          <Select value={targetInstance} onValueChange={setTargetInstance}>
            <SelectTrigger className="h-8 w-60 border-0 bg-card text-xs font-bold">
              <SelectValue placeholder={t("browse.selectInstance")} />
            </SelectTrigger>
            <SelectContent>
              {instances.map((item) => (
                <SelectItem key={item.id} value={item.id}>
                  {item.name} · {item.gameVersion}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Link
            to={`/instances/${targetInstance}`}
            className="ml-auto hidden text-[11px] font-bold text-muted-foreground transition-colors hover:text-foreground sm:block"
          >
            {t("browse.openInstance")}
          </Link>
        </div>
      ) : (
        <div className="flex flex-wrap items-center gap-2 rounded-full bg-secondary-container/50 px-4 py-2.5 text-xs font-semibold">
          <Package className="h-4 w-4" />
          <span>{t("browse.project.noInstance")}</span>
          <Link
            to="/instances?create=1"
            className="ml-auto rounded-full bg-primary px-3 py-1 text-[11px] font-bold text-primary-foreground"
          >
            {t("instances.create")}
          </Link>
        </div>
      )}

      <div className="flex flex-wrap gap-1.5">
        {TYPES.map((type) => (
          <button
            key={type}
            type="button"
            onClick={() => {
              const next = { ...form, type };
              setForm(next);
              setApplied(next);
            }}
            className={cn(
              "rounded-full px-3.5 py-1.5 text-xs font-bold transition-colors",
              form.type === type
                ? "md3-chip-active bg-secondary text-secondary-foreground"
                : "bg-card text-muted-foreground hover:text-foreground",
            )}
          >
            {t(`browse.type.${type}`)}
          </button>
        ))}
      </div>

      <form
        onSubmit={(event) => {
          event.preventDefault();
          apply();
        }}
        className="flex gap-2"
      >
        <div className="relative flex-1">
          <Search className="pointer-events-none absolute left-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={form.q}
            onChange={(event) => setForm({ ...form, q: event.target.value })}
            placeholder={t("top.search")}
            className="pl-11"
          />
        </div>
        <Button type="submit">{t("common.search")}</Button>
      </form>

      {showFilters ? (
        <Card>
          <CardContent className="grid gap-3 p-4 sm:grid-cols-2 lg:grid-cols-5">
            <div className="space-y-1.5">
              <Label className="text-xs">{t("browse.gameVersion")}</Label>
              <Input
                value={form.gameVersion}
                onChange={(event) =>
                  setForm({ ...form, gameVersion: event.target.value })
                }
                placeholder="1.21.1"
                className="h-8 text-xs"
              />
            </div>
            <div className="space-y-1.5">
              <Label className="text-xs">{t("browse.loader")}</Label>
              <Select
                value={form.loader || "any"}
                onValueChange={(value) =>
                  setForm({ ...form, loader: value === "any" ? "" : value })
                }
              >
                <SelectTrigger className="h-8 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="any">{t("browse.any")}</SelectItem>
                  {LOADERS.filter(Boolean).map((loader) => (
                    <SelectItem key={loader} value={loader}>
                      {loader === "neoforge" ? "NeoForge" : loader[0].toUpperCase() + loader.slice(1)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label className="text-xs">{t("browse.category")}</Label>
              <Input
                value={form.category}
                onChange={(event) =>
                  setForm({ ...form, category: event.target.value })
                }
                placeholder={t("browse.any")}
                className="h-8 text-xs"
              />
            </div>
            <div className="flex items-end gap-2 sm:col-span-2">
              <Button size="sm" onClick={apply} className="h-8">
                {t("browse.apply")}
              </Button>
              <Button size="sm" variant="outline" onClick={reset} className="h-8">
                {t("browse.reset")}
              </Button>
            </div>
          </CardContent>
        </Card>
      ) : null}

      {cfMissing ? (
        <div className="flex flex-wrap items-center gap-2 rounded-[20px] bg-secondary-container/50 p-3 text-xs font-medium text-muted-foreground">
          <Settings2 className="h-4 w-4 text-amber-600" />
          <span className="font-medium text-foreground">{t("browse.cfKeyMissing")}</span>
          <span className="hidden sm:inline">{t("browse.cfKeyMissingDesc")}</span>
          <Button variant="link" size="sm" className="ml-auto h-auto p-0" asChild>
            <Link to="/settings">{t("browse.openSettings")}</Link>
          </Button>
        </div>
      ) : null}

      <div className="flex items-center justify-between text-xs text-muted-foreground">
        <span className="flex items-center gap-2">
          {query.isPending ? (
            <span className="inline-block h-3 w-20 animate-pulse rounded-full bg-surface-high" />
          ) : (
            <span>
              {t("browse.total")}: {total}
            </span>
          )}
          {query.isPlaceholderData ? (
            <Badge variant="secondary" className="text-[10px]">
              {t("browse.cached")}
            </Badge>
          ) : null}
        </span>
        {query.isFetching && !query.isFetchingNextPage ? (
          <span className="flex items-center gap-1">
            <Loader2 className="h-3 w-3 animate-spin" />
            {t("common.loading")}
          </span>
        ) : null}
      </div>

      {query.isPending ? (
        <div className="grid gap-3 sm:grid-cols-2">
          {Array.from({ length: 6 }).map((_, index) => (
            <div
              key={index}
              className="flex gap-3 rounded-[24px] bg-card p-3.5"
            >
              <div className="h-14 w-14 shrink-0 animate-pulse rounded-2xl bg-surface-high" />
              <div className="min-w-0 flex-1 space-y-2 py-0.5">
                <div className="h-3.5 w-2/3 animate-pulse rounded-full bg-surface-high" />
                <div className="h-2.5 w-full animate-pulse rounded-full bg-surface-high/80" />
                <div className="h-2.5 w-1/2 animate-pulse rounded-full bg-surface-high/80" />
              </div>
            </div>
          ))}
        </div>
      ) : hits.length === 0 ? (
        <EmptyState
          icon={Compass}
          title={t("browse.noResults")}
          description={t("browse.noResultsDesc")}
        />
      ) : (
        <>
          <div className="md3-stagger grid gap-3 sm:grid-cols-2">
            {hits.map((project) => (
              <ProjectCard
                key={`${project.source}-${project.id}`}
                project={project}
                instanceId={targetInstance || instanceParam}
                onNavigate={rememberScroll}
              />
            ))}
          </div>
          <div ref={sentinel} className="h-8" />
          {query.hasNextPage ? (
            <div className="flex justify-center">
              <Button
                variant="outline"
                size="sm"
                loading={query.isFetchingNextPage}
                onClick={() => void query.fetchNextPage()}
              >
                {query.isFetchingNextPage ? t("browse.loadingMore") : t("browse.loadMore")}
              </Button>
            </div>
          ) : null}
        </>
      )}
    </div>
  );
}
