import React from "react";
import ReactDOM from "react-dom/client";
import { HashRouter } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { Toaster } from "sonner";
import App from "./App";
import { ErrorBoundary } from "@/components/common/ErrorBoundary";
import { TooltipProvider } from "@/components/ui/tooltip";
import "./i18n";
import "@fontsource-variable/manrope";
import "./index.css";

const isTauriRuntime = "__TAURI_INTERNALS__" in window;

document.addEventListener("contextmenu", (event) => {
  const target = event.target as HTMLElement | null;
  if (target?.closest("input, textarea")) return;
  event.preventDefault();
});

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: 1,
      refetchOnWindowFocus: false,
      staleTime: 15_000,
    },
  },
});

const root = document.getElementById("root");
if (!root) throw new Error("Root element #root not found");

ReactDOM.createRoot(root).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <HashRouter>
        <TooltipProvider delayDuration={250}>
          <ErrorBoundary>
            <App />
          </ErrorBoundary>
          <Toaster
            position="bottom-right"
            richColors
            closeButton
            toastOptions={{ className: "text-sm" }}
          />
        </TooltipProvider>
      </HashRouter>
    </QueryClientProvider>
  </React.StrictMode>,
);

if (isTauriRuntime) {
  let requested = false;
  const requestShow = () => {
    if (requested) return;
    requested = true;
    void invoke("show_launcher_window").catch(() => undefined);
  };
  const showAfterPaint = () => {
    requestAnimationFrame(() => requestAnimationFrame(requestShow));
  };

  if (root.childElementCount > 0) {
    showAfterPaint();
  } else {
    const observer = new MutationObserver(() => {
      if (root.childElementCount > 0) {
        observer.disconnect();
        showAfterPaint();
      }
    });
    observer.observe(root, { childList: true });
    window.setTimeout(() => {
      observer.disconnect();
      requestShow();
    }, 2000);
  }
}
