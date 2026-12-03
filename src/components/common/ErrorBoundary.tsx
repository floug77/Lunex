import React from "react";
import { AlertTriangle, Copy, RotateCw } from "lucide-react";
import { toast } from "sonner";
import i18n from "@/i18n";
import { Button } from "@/components/ui/button";

interface ErrorBoundaryState {
  error: Error | null;
  info: string;
}

export class ErrorBoundary extends React.Component<
  { children: React.ReactNode },
  ErrorBoundaryState
> {
  state: ErrorBoundaryState = { error: null, info: "" };

  static getDerivedStateFromError(error: Error): Partial<ErrorBoundaryState> {
    return { error };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo) {
    this.setState({ info: info.componentStack ?? "" });
    console.error("Lunex UI error:", error, info);
  }

  private reload = () => {
    window.location.reload();
  };

  private copy = async () => {
    const { error, info } = this.state;
    const text = `${error?.stack ?? error?.message ?? "Unknown error"}\n\n${info}`;
    try {
      await navigator.clipboard.writeText(text);
      toast.success(i18n.t("errors.copied", { defaultValue: "Скопировано" }));
    } catch {
      toast.error(i18n.t("errors.copyFailed", { defaultValue: "Не удалось скопировать" }));
    }
  };

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;

    return (
      <div className="flex h-full min-h-0 items-center justify-center bg-background p-8">
        <div className="w-full max-w-lg rounded-2xl border border-border bg-card p-7 shadow-sm">
          <div className="mb-4 flex items-center gap-3">
            <span className="flex h-10 w-10 items-center justify-center rounded-xl bg-destructive/10 text-destructive">
              <AlertTriangle className="h-5 w-5" />
            </span>
            <div>
              <h1 className="text-lg font-semibold tracking-tight">
                {i18n.t("errors.renderCrashTitle", {
                  defaultValue: "Интерфейс не смог загрузиться",
                })}
              </h1>
              <p className="text-sm text-muted-foreground">
                {i18n.t("errors.renderCrashHint", {
                  defaultValue:
                    "Перезапустите интерфейс. Если ошибка повторяется — скопируйте детали и приложите их к отчёту.",
                })}
              </p>
            </div>
          </div>
          <pre className="mb-4 max-h-48 overflow-auto rounded-lg bg-muted p-3 text-xs text-muted-foreground">
            {error.message}
          </pre>
          <div className="flex flex-wrap gap-2">
            <Button onClick={this.reload}>
              <RotateCw className="h-4 w-4" />
              {i18n.t("errors.reload", { defaultValue: "Перезапустить" })}
            </Button>
            <Button variant="outline" onClick={this.copy}>
              <Copy className="h-4 w-4" />
              {i18n.t("errors.copyDetails", { defaultValue: "Скопировать детали" })}
            </Button>
          </div>
        </div>
      </div>
    );
  }
}
