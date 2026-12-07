import * as React from "react";

export type ThemePreset = "solar-dusk" | "cosmic-night";
export type ThemeMode = "light" | "dark";

export interface ThemePresetMeta {
  id: ThemePreset;
  label: string;
  fontSans: string;
  fontMono: string;
  radius: string;
  description: string;
}

export const THEME_PRESETS: ThemePresetMeta[] = [
  {
    id: "solar-dusk",
    label: "Solar Dusk",
    fontSans: "Oxanium",
    fontMono: "Fira Code",
    radius: "0.3rem",
    description: "Warm amber & stone palette with crisp geometric typography.",
  },
  {
    id: "cosmic-night",
    label: "Cosmic Night",
    fontSans: "Inter",
    fontMono: "JetBrains Mono",
    radius: "0.5rem",
    description: "Indigo & violet palette with soft rounded surfaces.",
  },
];

const PRESET_STORAGE_KEY = "harness-theme-preset";
const MODE_STORAGE_KEY = "harness-theme-mode";

function readStoredPreset(): ThemePreset {
  try {
    const raw = window.localStorage.getItem(PRESET_STORAGE_KEY);
    if (raw === "solar-dusk" || raw === "cosmic-night") return raw;
  } catch {
    // ignore storage errors
  }
  return "solar-dusk";
}

function readStoredMode(): ThemeMode {
  try {
    const raw = window.localStorage.getItem(MODE_STORAGE_KEY);
    if (raw === "light" || raw === "dark") return raw;
  } catch {
    // ignore storage errors
  }
  return "light";
}

interface ThemeContextValue {
  preset: ThemePreset;
  mode: ThemeMode;
  setPreset: (preset: ThemePreset) => void;
  setMode: (mode: ThemeMode) => void;
  toggleMode: () => void;
}

const ThemeContext = React.createContext<ThemeContextValue | null>(null);

export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const [preset, setPresetState] = React.useState<ThemePreset>(() =>
    readStoredPreset()
  );
  const [mode, setModeState] = React.useState<ThemeMode>(() =>
    readStoredMode()
  );

  React.useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = preset;
    root.classList.toggle("dark", mode === "dark");
    try {
      window.localStorage.setItem(PRESET_STORAGE_KEY, preset);
      window.localStorage.setItem(MODE_STORAGE_KEY, mode);
    } catch {
      // ignore storage errors
    }
  }, [preset, mode]);

  const setPreset = React.useCallback((next: ThemePreset) => {
    setPresetState(next);
  }, []);

  const setMode = React.useCallback((next: ThemeMode) => {
    setModeState(next);
  }, []);

  const toggleMode = React.useCallback(() => {
    setModeState((prev) => (prev === "dark" ? "light" : "dark"));
  }, []);

  const value = React.useMemo(
    () => ({ preset, mode, setPreset, setMode, toggleMode }),
    [preset, mode, setPreset, setMode, toggleMode]
  );

  return (
    <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>
  );
}

export function useTheme(): ThemeContextValue {
  const ctx = React.useContext(ThemeContext);
  if (!ctx) {
    throw new Error("useTheme must be used within a ThemeProvider");
  }
  return ctx;
}
