import { Link } from "react-router-dom";
import { useTranslation } from "react-i18next";
import {
  Compass,
  Download,
  Heart,
  Trash2,
  UserRound,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { PageHeader } from "@/components/common/PageHeader";
import { EmptyState } from "@/components/common/EmptyState";
import {
  clearFavorites,
  removeFavorite,
  useFavorites,
} from "@/lib/favorites";
import { formatCompact } from "@/lib/format";

export default function Favorites() {
  const { t } = useTranslation();
  const favorites = useFavorites();

  return (
    <div className="mx-auto w-full max-w-[1240px] space-y-4 px-6 pb-10 pt-5">
      <PageHeader
        title={t("favorites.title")}
        description={t("favorites.subtitle")}
        actions={
          favorites.length > 0 ? (
            <Button
              variant="outline"
              size="sm"
              onClick={() => clearFavorites()}
            >
              <Trash2 className="h-4 w-4" />
              {t("favorites.clear")}
            </Button>
          ) : null
        }
      />

      {favorites.length === 0 ? (
        <EmptyState
          icon={Heart}
          title={t("favorites.empty")}
          description={t("favorites.emptyDesc")}
          action={
            <Button variant="outline" asChild>
              <Link to="/browse">
                <Compass className="h-4 w-4" />
                {t("favorites.browse")}
              </Link>
            </Button>
          }
        />
      ) : (
        <div className="md3-stagger grid gap-3 sm:grid-cols-2">
          {favorites.map((project) => (
            <Card key={`${project.source}-${project.id}`}>
              <CardContent className="flex gap-3 p-3">
                <Link
                  to={`/browse/${project.source}/${encodeURIComponent(project.id)}`}
                  className="flex h-14 w-14 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-muted"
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
                </Link>
                <div className="min-w-0 flex-1">
                  <div className="flex items-start gap-2">
                    <Link
                      to={`/browse/${project.source}/${encodeURIComponent(project.id)}`}
                      className="truncate text-sm font-semibold hover:text-primary"
                    >
                      {project.name}
                    </Link>
                    <Badge variant="outline" className="ml-auto shrink-0 text-[10px]">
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
                    <Button
                      variant="ghost"
                      size="sm"
                      className="ml-auto h-7 px-2 text-[11px] text-muted-foreground hover:text-destructive"
                      onClick={() => removeFavorite(project.source, project.id)}
                    >
                      <Trash2 className="h-3 w-3" />
                      {t("favorites.remove")}
                    </Button>
                  </div>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
