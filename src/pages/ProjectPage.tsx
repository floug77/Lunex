import { useEffect, useMemo, useState } from "react";
import { useNavigate, useParams, useSearchParams } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import {
  ArrowLeft,
  CalendarDays,
  CheckCircle2,
  Compass,
  Download,
  ExternalLink,
  Heart,
  Info,
  Loader2,
  Package,
  Upload,
  XCircle,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { EmptyState } from "@/components/common/EmptyState";
import { Loading } from "@/components/common/Loading";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { toggleFavorite, useFavorites } from "@/lib/favorites";
import {
  formatCompact,
  formatDate,
  loaderLabel,
  projectTypeLabel,
} from "@/lib/format";
import { cn } from "@/lib/utils";
import { sharedElementName, takeSharedElement } from "@/lib/viewTransition";
import { useAppStore } from "@/stores/app";
import type { InstallOutcome, ProjectVersion } from "@/types";

interface OutcomeState {
  outcome: InstallOutcome;
  instanceId: string;
}

function readCatalogInstance(): string | null {
  try {
    return localStorage.getItem("lunex.browse.instance");
  } catch {
    return null;
  }
}

export default function ProjectPage() {
  const { t } = useTranslation();
  const { source = "", projectId = "" } = useParams();
  const decodedId = decodeURIComponent(projectId);
  const [searchParams] = useSearchParams();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const instances = useAppStore((state) => state.instances);
  const selected = useAppStore((state) => state.selectedInstanceId);
  const patchInstance = useAppStore((state) => state.patchInstance);
  const setSelected = useAppStore((state) => state.setSelectedInstance);
  const refreshInstances = useAppStore((state) => state.refreshInstances);

  const instanceParam = searchParams.get("instance");
  const [instanceId, setInstanceId] = useState(
    instanceParam || readCatalogInstance() || selected || "",
  );
  const [versionId, setVersionId] = useState("");
  const [allVersions, setAllVersions] = useState(false);
  const [tab, setTab] = useState("about");
  const [installing, setInstalling] = useState<string | null>(null);
  const [outcome, setOutcome] = useState<OutcomeState | null>(null);
  const [pickingUp, setPickingUp] = useState(false);
  const [shared] = useState(() => takeSharedElement());

  const project = useQuery({
    queryKey: ["project", source, decodedId],
    queryFn: () => api.getProject(source, decodedId),
  });

  const favorites = useFavorites();
  const saved = favorites.some(
    (item) => item.source === source && item.id === decodedId,
  );

  const instance = instances.find((item) => item.id === instanceId) ?? null;
  const projectType = project.data?.projectType ?? "mod";
  const isModpack = projectType === "modpack";

  useEffect(() => {
    if (!instanceId && instances.length > 0) setInstanceId(instances[0].id);
  }, [instanceId, instances]);

  const versions = useQuery({
    queryKey: [
      "project-versions",
      source,
      decodedId,
      projectType,
      allVersions ? "all" : instance?.gameVersion ?? "any",
      allVersions ? "all" : instance?.loader.type ?? "any",
    ],
    queryFn: () =>
      api.getProjectVersions({
        source,
        projectId: decodedId,
        kind: projectType,
        gameVersion: allVersions || isModpack ? null : instance?.gameVersion ?? null,
        loader:
          allVersions || isModpack || !instance || instance.loader.type === "vanilla"
            ? null
            : instance.loader.type,
      }),
    enabled: !!project.data,
  });

  useEffect(() => {
    const list = versions.data;
    if (!list || list.length === 0) {
      setVersionId("");
      return;
    }
    if (!list.some((item) => item.id === versionId)) {
      setVersionId(list[0].id);
    }
  }, [versions.data, versionId]);

  const selectedVersion = useMemo(
    () => versions.data?.find((item) => item.id === versionId) ?? null,
    [versions.data, versionId],
  );

  if (project.isPending) {
    return <Loading label={t("common.loading")} />;
  }

  if (project.isError || !project.data) {
    return (
      <div className="mx-auto w-full max-w-4xl p-6">
        <EmptyState
          icon={Compass}
          title={t("errors.generic")}
          description={String(project.error ?? "")}
          action={
            <Button variant="outline" onClick={() => navigate(-1)}>
              <ArrowLeft className="h-4 w-4" />
              {t("browse.project.back")}
            </Button>
          }
        />
      </div>
    );
  }

  const data = project.data;
  const sharedName =
    shared && shared.source === source && shared.id === decodedId
      ? sharedElementName(source, decodedId)
      : undefined;

  function isCompatible(version: ProjectVersion) {
    if (isModpack || !instance) return true;
    const gameOk =
      version.gameVersions.length === 0 ||
      version.gameVersions.includes(instance.gameVersion);
    const loaderOk =
      instance.loader.type === "vanilla" ||
      version.loaders.length === 0 ||
      version.loaders.includes(instance.loader.type);
    return gameOk && loaderOk;
  }

  async function invalidateContent(targetInstanceId: string) {
    await queryClient.invalidateQueries({ queryKey: ["mods", targetInstanceId] });
    await queryClient.invalidateQueries({ queryKey: ["packs", targetInstanceId] });
  }

  async function install(version: ProjectVersion) {
    if (installing) return;
    if (isModpack) {
      setInstalling(version.id);
      try {
        const result = await api.installModpack({
          source,
          projectId: decodedId,
          versionId: version.id,
          name: data.name,
        });
        patchInstance(result.instance);
        setSelected(result.instance.id);
        await refreshInstances();
        toast.success(t("browse.project.modpackCreated"));
        if (result.manual.length > 0) {
          setOutcome({
            outcome: { installed: [], manual: result.manual, skipped: [] },
            instanceId: result.instance.id,
          });
        }
        navigate(`/instances/${result.instance.id}`);
      } catch (error) {
        toastError(t, error);
      } finally {
        setInstalling(null);
      }
      return;
    }

    if (!instanceId) {
      toast.error(t("browse.project.noInstance"));
      return;
    }

    setInstalling(version.id);
    try {
      const result = await api.installContent({
        instanceId,
        source,
        projectId: decodedId,
        versionId: version.id,
        kind: projectType,
      });
      await invalidateContent(instanceId);
      const parts: string[] = [];
      if (result.installed.length > 0) {
        parts.push(`${t("browse.installSuccess")}: ${result.installed.length}`);
      }
      if (result.manual.length > 0) {
        parts.push(`${t("browse.installManual")}: ${result.manual.length}`);
      }
      if (result.skipped.length > 0) {
        parts.push(`${t("browse.installSkipped")}: ${result.skipped.length}`);
      }
      if (parts.length === 0) parts.push(t("common.success"));
      toast.success(parts.join(" · "));
      if (result.manual.length > 0 || result.skipped.length > 0) {
        setOutcome({ outcome: result, instanceId });
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setInstalling(null);
    }
  }

  async function pickup() {
    if (!outcome) return;
    setPickingUp(true);
    try {
      const expected = outcome.outcome.manual.map((file) => file.fileName);
      const picked = await api.pickupDownloads({
        instanceId: outcome.instanceId,
        kind: projectType,
        expected,
      });
      await invalidateContent(outcome.instanceId);
      if (picked.length > 0) {
        toast.success(`${t("common.success")}: ${picked.length}`);
        setOutcome({
          ...outcome,
          outcome: {
            ...outcome.outcome,
            manual: outcome.outcome.manual.filter(
              (file) => !picked.includes(file.fileName),
            ),
          },
        });
      } else {
        toast.error(t("errors.not_found"));
      }
    } catch (error) {
      toastError(t, error);
    } finally {
      setPickingUp(false);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[1100px] space-y-5 px-6 pb-10 pt-5">
      <Button variant="ghost" size="sm" onClick={() => navigate("/browse")}>
        <ArrowLeft className="h-4 w-4" />
        {t("browse.project.back")}
      </Button>

      <Card className="overflow-hidden">
        <CardContent className="flex flex-col gap-5 p-5 md:flex-row md:items-start">
          <div
            className="flex h-20 w-20 shrink-0 items-center justify-center overflow-hidden rounded-3xl bg-surface-high"
            style={sharedName ? { viewTransitionName: sharedName } : undefined}
          >
            {data.iconUrl ? (
              <img src={data.iconUrl} alt={data.name} className="h-full w-full object-cover" />
            ) : (
              <Compass className="h-8 w-8 text-muted-foreground" />
            )}
          </div>

          <div className="min-w-0 flex-1 space-y-2">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-3xl font-extrabold tracking-tight">{data.name}</h1>
              <Badge variant="secondary">{projectTypeLabel(data.projectType)}</Badge>
              <Badge variant="outline">
                {data.source === "curseforge" ? "CurseForge" : "Modrinth"}
              </Badge>
              <Button
                variant="ghost"
                size="sm"
                className={cn(
                  "h-7 gap-1.5 px-2 text-xs",
                  saved && "text-rose-500 hover:text-rose-500",
                )}
                onClick={() => toggleFavorite(data)}
              >
                <Heart
                  className={cn("h-3.5 w-3.5", saved && "fill-current")}
                />
                {t(saved ? "favorites.saved" : "favorites.add")}
              </Button>
            </div>
            <p className="text-sm text-muted-foreground">{data.summary}</p>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
              <span>
                {t("browse.project.by")}: <span className="text-foreground">{data.author}</span>
              </span>
              <span className="flex items-center gap-1">
                <Download className="h-3.5 w-3.5" />
                {formatCompact(data.downloads)}
              </span>
              <span className="flex items-center gap-1">
                <Heart className="h-3.5 w-3.5" />
                {formatCompact(data.followers)}
              </span>
              {data.updated ? (
                <span className="flex items-center gap-1">
                  <CalendarDays className="h-3.5 w-3.5" />
                  {formatDate(data.updated)}
                </span>
              ) : null}
              {data.license ? <span>{t("browse.project.license")}: {data.license}</span> : null}
            </div>
            <div className="flex flex-wrap gap-1.5">
              {data.categories.map((category) => (
                <Badge key={category} variant="outline" className="text-[10px]">
                  {category}
                </Badge>
              ))}
              {data.loaders.slice(0, 4).map((loader) => (
                <Badge key={loader} variant="secondary" className="text-[10px]">
                  {loaderLabel(loader)}
                </Badge>
              ))}
            </div>
          </div>

          <div className="w-full shrink-0 space-y-2 md:w-64">
            {isModpack ? (
              <p className="rounded-lg bg-primary/5 p-2.5 text-[11px] text-muted-foreground">
                {t("browse.project.modpackHint")}
              </p>
            ) : (
              <div className="space-y-1.5">
                <p className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
                  {t("browse.installTo")}
                </p>
                <Select value={instanceId} onValueChange={setInstanceId}>
                  <SelectTrigger className="h-10 text-xs">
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
              </div>
            )}

            <div className="space-y-1.5">
              <div className="flex items-center justify-between gap-2">
                <p className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
                  {t("browse.project.versions")}
                </p>
                <span className="flex items-center gap-1 text-[10px] font-bold text-muted-foreground">
                  {versions.isFetching ? (
                    <Loader2 className="h-3 w-3 animate-spin" />
                  ) : null}
                  {versions.data?.length ?? 0}
                </span>
              </div>

              {!isModpack ? (
                <div className="inline-flex w-full rounded-full bg-surface-high p-1">
                  <button
                    type="button"
                    aria-pressed={!allVersions}
                    onClick={() => setAllVersions(false)}
                    className={cn(
                      "flex-1 rounded-full px-2 py-1.5 text-[11px] font-bold transition-colors",
                      !allVersions
                        ? "md3-chip-active bg-secondary text-secondary-foreground"
                        : "text-muted-foreground hover:text-foreground",
                    )}
                  >
                    {t("browse.project.compatibleVersions")}
                  </button>
                  <button
                    type="button"
                    aria-pressed={allVersions}
                    onClick={() => setAllVersions(true)}
                    className={cn(
                      "flex-1 rounded-full px-2 py-1.5 text-[11px] font-bold transition-colors",
                      allVersions
                        ? "md3-chip-active bg-secondary text-secondary-foreground"
                        : "text-muted-foreground hover:text-foreground",
                    )}
                  >
                    {t("browse.project.allVersions")}
                  </button>
                </div>
              ) : null}
            </div>

            <Select
              value={versionId}
              onValueChange={setVersionId}
              disabled={(versions.data?.length ?? 0) === 0}
            >
              <SelectTrigger className="h-10 text-xs">
                <SelectValue
                  placeholder={
                    versions.isFetching
                      ? t("common.loading")
                      : t("browse.project.noVersions")
                  }
                />
              </SelectTrigger>
              <SelectContent>
                {(versions.data ?? []).map((version) => (
                  <SelectItem key={version.id} value={version.id}>
                    {version.versionNumber}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>

            <Button
              className="w-full"
              disabled={
                !selectedVersion ||
                (!isModpack && !instanceId) ||
                (selectedVersion ? installing !== null : false)
              }
              loading={!!installing}
              onClick={() => selectedVersion && void install(selectedVersion)}
            >
              <Package className="h-4 w-4" />
              {isModpack ? t("browse.project.installModpack") : t("browse.project.install")}
            </Button>

            {data.source === "curseforge" ? (
              <p className="flex items-start gap-1.5 rounded-lg bg-muted/50 p-2 text-[10px] text-muted-foreground">
                <Info className="mt-0.5 h-3 w-3 shrink-0" />
                {t("browse.project.curseforgeManual")}
              </p>
            ) : null}

            {!isModpack && instances.length === 0 ? (
              <Button variant="link" size="sm" className="w-full" asChild>
                <a href="#/instances">{t("browse.project.noInstance")}</a>
              </Button>
            ) : null}
          </div>
        </CardContent>
      </Card>

      <Tabs value={tab} onValueChange={setTab}>
        <TabsList className="h-auto flex-wrap">
          <TabsTrigger value="about">{t("browse.project.about")}</TabsTrigger>
          <TabsTrigger value="versions">{t("browse.project.versions")}</TabsTrigger>
          {data.gallery.length > 0 ? (
            <TabsTrigger value="gallery">{t("browse.project.gallery")}</TabsTrigger>
          ) : null}
          {data.links.length > 0 ? (
            <TabsTrigger value="links">{t("browse.project.links")}</TabsTrigger>
          ) : null}
        </TabsList>

        <TabsContent value="about">
          <Card>
            <CardContent className="p-5">
              {data.body ? (
                <div className="markdown">
                  <ReactMarkdown remarkPlugins={[remarkGfm]}>{data.body}</ReactMarkdown>
                </div>
              ) : (
                <p className="text-sm text-muted-foreground">{t("common.noResults")}</p>
              )}
            </CardContent>
          </Card>
        </TabsContent>

        <TabsContent value="versions">
          <div className="space-y-2">
            {(versions.data ?? []).length === 0 ? (
              <EmptyState
                icon={Package}
                title={t("browse.project.noVersions")}
                description={t("browse.noResultsDesc")}
              />
            ) : (
              versions.data!.map((version) => {
                const compatible = isCompatible(version);
                return (
                  <Card key={version.id} className={cn(!compatible && "opacity-75")}>
                    <CardContent className="space-y-2 p-4">
                      <div className="flex flex-wrap items-center gap-2">
                        <p className="text-sm font-semibold">{version.name}</p>
                        <Badge variant="outline" className="text-[10px]">
                          {version.versionNumber}
                        </Badge>
                        {instance && !isModpack ? (
                          compatible ? (
                            <Badge variant="success" className="text-[10px]">
                              {t("browse.project.compatible")}
                            </Badge>
                          ) : (
                            <Badge variant="warning" className="text-[10px]">
                              {t("browse.project.incompatibleVersion")}
                            </Badge>
                          )
                        ) : null}
                        <span className="ml-auto flex items-center gap-3 text-[11px] text-muted-foreground">
                          <span className="flex items-center gap-1">
                            <Download className="h-3 w-3" />
                            {formatCompact(version.downloads)}
                          </span>
                          {version.datePublished ? (
                            <span>{formatDate(version.datePublished)}</span>
                          ) : null}
                        </span>
                      </div>

                      <div className="flex flex-wrap gap-1">
                        {version.gameVersions.slice(0, 6).map((gameVersion) => (
                          <Badge key={gameVersion} variant="secondary" className="text-[10px]">
                            {gameVersion}
                          </Badge>
                        ))}
                        {version.loaders.map((loader) => (
                          <Badge key={loader} variant="outline" className="text-[10px]">
                            {loaderLabel(loader)}
                          </Badge>
                        ))}
                      </div>

                      {version.dependencies.length > 0 ? (
                        <p className="text-[11px] text-muted-foreground">
                          {t("browse.project.dependencies")}:{" "}
                          {version.dependencies
                            .map((dep) => dep.name || dep.projectId || dep.kind)
                            .join(", ")}
                        </p>
                      ) : null}

                      <div className="flex items-center gap-2 pt-1">
                        <Button
                          size="sm"
                          disabled={
                            !compatible ||
                            (!isModpack && !instanceId) ||
                            installing !== null
                          }
                          loading={installing === version.id}
                          onClick={() => void install(version)}
                        >
                          <Package className="h-3.5 w-3.5" />
                          {isModpack
                            ? t("browse.project.installAsInstance")
                            : t("browse.project.install")}
                        </Button>
                        {version.changelog ? (
                          <details className="min-w-0 flex-1">
                            <summary className="cursor-pointer text-[11px] text-muted-foreground">
                              {t("browse.project.changelog")}
                            </summary>
                            <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-muted/40 p-2 font-sans text-[11px] leading-5 scrollbar-thin">
                              {version.changelog.slice(0, 5000)}
                            </pre>
                          </details>
                        ) : null}
                      </div>
                    </CardContent>
                  </Card>
                );
              })
            )}
          </div>
        </TabsContent>

        {data.gallery.length > 0 ? (
          <TabsContent value="gallery">
            <div className="grid gap-3 sm:grid-cols-2">
              {data.gallery.map((image, index) => (
                <figure
                  key={`${image.url}-${index}`}
                  className="overflow-hidden rounded-3xl bg-card"
                >
                  <img
                    src={image.url}
                    alt={image.title ?? data.name}
                    className="max-h-72 w-full object-cover"
                    loading="lazy"
                  />
                  {image.title ? (
                    <figcaption className="px-3 py-2 text-xs text-muted-foreground">
                      {image.title}
                    </figcaption>
                  ) : null}
                </figure>
              ))}
            </div>
          </TabsContent>
        ) : null}

        {data.links.length > 0 ? (
          <TabsContent value="links">
            <Card>
              <CardContent className="divide-y divide-border/70 p-0">
                {data.links.map((link) => (
                  <button
                    key={link.url}
                    type="button"
                    onClick={() =>
                      void api.openUrl(link.url).catch((error) => toastError(t, error))
                    }
                    className="flex w-full items-center gap-2 px-4 py-3 text-left text-sm hover:bg-accent"
                  >
                    <ExternalLink className="h-4 w-4 text-muted-foreground" />
                    <span className="min-w-0 flex-1 truncate">{link.label}</span>
                    <span className="max-w-[50%] truncate text-[11px] text-muted-foreground">
                      {link.url}
                    </span>
                  </button>
                ))}
              </CardContent>
            </Card>
          </TabsContent>
        ) : null}
      </Tabs>

      <Dialog open={!!outcome} onOpenChange={(open) => !open && setOutcome(null)}>
        <DialogContent className="max-h-[85vh] max-w-xl overflow-y-auto scrollbar-thin">
          <DialogHeader>
            <DialogTitle>{t("browse.install")}</DialogTitle>
            <DialogDescription>
              {outcome ? `${outcome.outcome.installed.length} · ${t("detail.mods.installed")}` : null}
            </DialogDescription>
          </DialogHeader>

          {outcome ? (
            <div className="space-y-3">
              {outcome.outcome.installed.length > 0 ? (
                <div className="space-y-1">
                  {outcome.outcome.installed.map((item) => (
                    <div key={item.fileName} className="flex items-center gap-2 text-xs">
                      <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-600" />
                      <span className="truncate">{item.title}</span>
                      <span className="ml-auto text-muted-foreground">{item.version}</span>
                    </div>
                  ))}
                </div>
              ) : null}

              {outcome.outcome.skipped.length > 0 ? (
                <div className="space-y-1">
                  {outcome.outcome.skipped.map((item, index) => (
                    <div key={`${item}-${index}`} className="flex items-center gap-2 text-xs text-muted-foreground">
                      <XCircle className="h-3.5 w-3.5 shrink-0" />
                      <span className="truncate">{item}</span>
                    </div>
                  ))}
                </div>
              ) : null}

              {outcome.outcome.manual.length > 0 ? (
                <div className="space-y-2 rounded-lg border border-amber-500/30 bg-amber-500/5 p-3">
                  <p className="text-xs font-semibold text-amber-700 dark:text-amber-400">
                    {t("browse.project.manual")}
                  </p>
                  {outcome.outcome.manual.map((file) => (
                    <div
                      key={file.fileName}
                      className="flex flex-col gap-1.5 rounded-md bg-card p-2 sm:flex-row sm:items-center"
                    >
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-xs font-medium">{file.title}</p>
                        <p className="truncate text-[10px] text-muted-foreground">
                          {file.fileName} · {file.reason}
                        </p>
                      </div>
                      {file.url ? (
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() =>
                            void api.openUrl(file.url).catch((error) => toastError(t, error))
                          }
                        >
                          <ExternalLink className="h-3 w-3" />
                          {t("common.openSite")}
                        </Button>
                      ) : null}
                    </div>
                  ))}
                  <Button size="sm" loading={pickingUp} onClick={() => void pickup()}>
                    <Upload className="h-3.5 w-3.5" />
                    {t("browse.project.pickup")}
                  </Button>
                </div>
              ) : null}
            </div>
          ) : null}

          <DialogFooter>
            <Button variant="outline" onClick={() => setOutcome(null)}>
              {t("common.close")}
            </Button>
            {outcome && !isModpack ? (
              <Button onClick={() => navigate(`/instances/${outcome.instanceId}`)}>
                {t("common.details")}
              </Button>
            ) : null}
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
