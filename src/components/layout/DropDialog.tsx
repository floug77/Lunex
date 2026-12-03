import { useEffect, useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { useQueryClient } from "@tanstack/react-query";
import { FileArchive } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { api } from "@/lib/api";
import { toastError } from "@/lib/errors";
import { useAppStore } from "@/stores/app";

interface DropDialogProps {
  open: boolean;
  files: string[];
  onOpenChange: (open: boolean) => void;
}

export function DropDialog({ open, files, onOpenChange }: DropDialogProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const instances = useAppStore((state) => state.instances);
  const selected = useAppStore((state) => state.selectedInstanceId);
  const [instanceId, setInstanceId] = useState(selected ?? instances[0]?.id ?? "");
  const [kind, setKind] = useState("mod");
  const [busy, setBusy] = useState(false);

  const inferred = useMemo(() => {
    const allJar = files.length > 0 && files.every((file) => /\.jar$/i.test(file));
    return allJar ? "mod" : "resourcepack";
  }, [files]);

  useEffect(() => {
    if (!open) return;
    setKind(inferred);
    setInstanceId(selected ?? instances[0]?.id ?? "");
  }, [open, inferred, selected, instances]);

  async function submit() {
    if (!instanceId || files.length === 0) return;
    setBusy(true);
    try {
      if (kind === "mod") {
        await api.addMods(instanceId, files);
      } else {
        await api.addPacks(instanceId, kind, files);
      }
      toast.success(t("common.success"));
      await queryClient.invalidateQueries({ queryKey: ["mods", instanceId] });
      await queryClient.invalidateQueries({ queryKey: ["packs", instanceId] });
      onOpenChange(false);
      navigate(`/instances/${instanceId}`);
    } catch (error) {
      toastError(t, error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-md">
        <DialogHeader>
          <DialogTitle>{t("detail.mods.add")}</DialogTitle>
          <DialogDescription>
            {files.length} {t("downloads.files")}
          </DialogDescription>
        </DialogHeader>

        <div className="max-h-40 space-y-1 overflow-y-auto rounded-lg border border-border/70 bg-muted/30 p-2 scrollbar-thin">
          {files.map((file) => (
            <div key={file} className="flex items-center gap-2 text-xs">
              <FileArchive className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
              <span className="truncate">{file.split(/[\\/]/).pop()}</span>
            </div>
          ))}
        </div>

        <div className="space-y-2">
          <Label>{t("browse.installTo")}</Label>
          <Select value={instanceId} onValueChange={setInstanceId}>
            <SelectTrigger>
              <SelectValue placeholder={t("browse.selectInstance")} />
            </SelectTrigger>
            <SelectContent>
              {instances.map((instance) => (
                <SelectItem key={instance.id} value={instance.id}>
                  {instance.name} · {instance.gameVersion}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>

        <div className="space-y-2">
          <Label>{t("common.details")}</Label>
          <Select value={kind} onValueChange={setKind}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="mod">{t("browse.type.mod")}</SelectItem>
              <SelectItem value="resourcepack">
                {t("browse.type.resourcepack")}
              </SelectItem>
              <SelectItem value="shader">{t("browse.type.shader")}</SelectItem>
              <SelectItem value="datapack">{t("browse.type.datapack")}</SelectItem>
            </SelectContent>
          </Select>
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button loading={busy} disabled={!instanceId} onClick={() => void submit()}>
            {t("common.add")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
