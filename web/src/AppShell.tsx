import { Outlet } from 'react-router-dom';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { ThemeProvider } from '@/context/ThemeContext';
import { AuthProvider } from '@/context/AuthContext';
import { Toaster } from '@/components/ui/Toast';

const queryClient = new QueryClient();

/** What the signed-in workspace needs. Public pages load without it. */
export function AppShell() {
  return <ThemeProvider defaultTheme="dark" storageKey="sennet-theme">
    <QueryClientProvider client={queryClient}>
      <AuthProvider>
        <Outlet />
        <Toaster />
      </AuthProvider>
    </QueryClientProvider>
  </ThemeProvider>;
}
