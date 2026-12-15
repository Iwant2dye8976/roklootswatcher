import React, { useState, useEffect, lazy, Suspense } from "react";
import { RefreshCw } from "lucide-react";
import { AppStoreProvider, useAppStore } from "./store/appStore";
import { Titlebar } from "./components/Titlebar";
import { Sidebar } from "./components/Sidebar";
import { GlobalFilterBar } from "./components/GlobalFilterBar";
import { CommandPalette } from "./components/CommandPalette";
import { InspectorDrawer } from "./components/InspectorDrawer";
import { ToastContainer } from "./components/ToastContainer";
import { ConfirmDialogProvider } from "./components/ConfirmDialog";
import { UpdateModal } from "./components/UpdateModal";

import { DashboardView } from "./features/dashboard/DashboardView";

const BattlesView = lazy(() =>
  import("./features/battles/BattlesView").then((m) => ({ default: m.BattlesView }))
);
const InventoryView = lazy(() =>
  import("./features/inventory/InventoryView").then((m) => ({ default: m.InventoryView }))
);
const SettingsView = lazy(() =>
  import("./features/settings/SettingsView").then((m) => ({ default: m.SettingsView }))
);
const LbStudioView = lazy(() =>
  import("./features/lb-studio/LbStudioView").then((m) => ({ default: m.LbStudioView }))
);
const OverlayView = lazy(() =>
  import("./features/overlay/OverlayView").then((m) => ({ default: m.OverlayView }))
);

const ViewLoadingFallback: React.FC = () => (
  <div className="flex-1 flex items-center justify-center p-8 text-neutral-400">
    <div className="w-5 h-5 border-2 border-primary border-t-transparent rounded-full animate-spin mr-3" />
    <span className="text-xs font-medium">Loading view...</span>
  </div>
);

const MainLayout: React.FC = () => {
  const {
    tab,
    language,
    updateInfo,
    updateModalOpen,
    setUpdateModalOpen,
    updateProgress,
    isUpdating,
    performUpdate,
  } = useAppStore();

  const renderActiveView = () => {
    switch (tab) {
      case 0:
        return <DashboardView />;
      case 1:
        return (
          <Suspense fallback={<ViewLoadingFallback />}>
            <BattlesView />
          </Suspense>
        );
      case 2:
        return (
          <Suspense fallback={<ViewLoadingFallback />}>
            <InventoryView />
          </Suspense>
        );
      case 3:
        return (
          <Suspense fallback={<ViewLoadingFallback />}>
            <SettingsView />
          </Suspense>
        );
      case 4:
        return (
          <Suspense fallback={<ViewLoadingFallback />}>
            <LbStudioView />
          </Suspense>
        );
      default:
        return <DashboardView />;
    }
  };

  return (
    <div className="flex flex-col h-screen w-screen bg-background text-foreground overflow-hidden">
      {/* Frameless Titlebar */}
      <Titlebar />

      {/* Main Body: Sidebar + Active View Area + Inspector Drawer */}
      <div className="flex flex-1 overflow-hidden relative">
        <Sidebar />

        <div className="flex flex-1 flex-col overflow-hidden bg-binance-canvas">
          {tab !== 4 && <GlobalFilterBar />}
          {renderActiveView()}
        </div>

        <InspectorDrawer />
      </div>

      <CommandPalette />
      <ToastContainer />
      {isUpdating && !updateModalOpen && (
        <button
          type="button"
          onClick={() => setUpdateModalOpen(true)}
          className="fixed bottom-4 right-4 z-40 flex items-center gap-2 px-3.5 py-2 rounded-lg bg-binance-card/95 backdrop-blur border border-binance-yellow/40 shadow-lg text-xs font-mono text-binance-body hover:bg-binance-elevated transition cursor-pointer"
        >
          <RefreshCw className="w-3.5 h-3.5 animate-spin text-binance-yellowSolid shrink-0" />
          <span>
            {updateProgress?.status === "verifying_checksum"
              ? (language === "en" ? "Verifying update..." : "Đang xác minh...")
              : updateProgress?.status === "ready_to_install"
              ? (language === "en" ? "Restarting..." : "Đang khởi động lại...")
              : `${language === "en" ? "Updating" : "Đang cập nhật"} ${Math.min(100, Math.max(0, updateProgress?.percent ?? 0)).toFixed(0)}%`}
          </span>
        </button>
      )}
      <UpdateModal
        isOpen={updateModalOpen}
        onClose={() => setUpdateModalOpen(false)}
        updateInfo={updateInfo}
        progress={updateProgress}
        isUpdating={isUpdating}
        onInstall={performUpdate}
        language={language}
      />
    </div>
  );
};

export const App: React.FC = () => {
  const [isOverlayRoute, setIsOverlayRoute] = useState(
    window.location.hash.startsWith("#/overlay")
  );

  useEffect(() => {
    const handleHashChange = () => {
      setIsOverlayRoute(window.location.hash.startsWith("#/overlay"));
    };
    window.addEventListener("hashchange", handleHashChange);
    return () => window.removeEventListener("hashchange", handleHashChange);
  }, []);

  if (isOverlayRoute) {
    return (
      <Suspense fallback={null}>
        <OverlayView />
      </Suspense>
    );
  }

  return (
    <AppStoreProvider>
      <ConfirmDialogProvider>
        <MainLayout />
      </ConfirmDialogProvider>
    </AppStoreProvider>
  );
};
