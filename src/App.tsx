import { useEffect } from 'react';
import { ToastContainer } from '@/components/common/Toast';
import { Sidebar } from '@/components/layout/Sidebar';
import { StatusBar } from '@/components/layout/StatusBar';
import { TitleBar } from '@/components/layout/TitleBar';
import { ChatPage } from '@/pages/ChatPage';
import { ProjectsPage } from '@/pages/ProjectsPage';
import { SkillsPage } from '@/pages/SkillsPage';
import { TeamworkPage } from '@/pages/TeamworkPage';
import { DocumentsPage } from '@/pages/DocumentsPage';
import { HistoryPage } from '@/pages/HistoryPage';
import { ModelsPage } from '@/pages/ModelsPage';
import { SettingsPage } from '@/pages/SettingsPage';
import { WelcomePage } from '@/pages/WelcomePage';
import { applyThemeToDom, useAuraStore } from '@/store/useAuraStore';

export function App() {
  const init = useAuraStore((s) => s.init);
  const activeRoute = useAuraStore((s) => s.activeRoute);
  const theme = useAuraStore((s) => s.settings.theme);

  useEffect(() => {
    void init();
  }, [init]);

  // Listen to OS theme changes when theme === 'system'
  useEffect(() => {
    if (theme !== 'system' || !window.matchMedia) return;
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const handler = () => applyThemeToDom('system');
    mq.addEventListener('change', handler);
    return () => mq.removeEventListener('change', handler);
  }, [theme]);

  const renderPage = () => {
    switch (activeRoute) {
      case 'welcome':
        return <WelcomePage />;
      case 'chat':
        return <ChatPage />;
      case 'projects':
        return <ProjectsPage />;
      case 'skills':
        return <SkillsPage />;
      case 'teamwork':
        return <TeamworkPage />;
      case 'models':
        return <ModelsPage />;
      case 'documents':
        return <DocumentsPage />;
      case 'history':
        return <HistoryPage />;
      case 'settings':
        return <SettingsPage />;
    }
  };

  return (
    <div className="h-screen w-screen flex flex-col aura-backdrop overflow-hidden text-aura-ink">
      <TitleBar />
      <div className="flex-1 min-h-0 flex overflow-hidden">
        <Sidebar />
        <main className="flex-1 min-w-0 h-full overflow-hidden">{renderPage()}</main>
      </div>
      <StatusBar />
      <ToastContainer />
    </div>
  );
}

export default App;
