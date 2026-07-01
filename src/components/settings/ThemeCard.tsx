import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { useT } from "@/i18n";
import { SKINS, type Skin } from "@/lib/skins";
import { useThemeStore } from "@/stores/themeStore";
import { cn } from "@/lib/utils";

function SkinSwatch({ skin, active, onSelect }: { skin: Skin; active: boolean; onSelect: () => void }) {
  const { t } = useT();

  return (
    <button
      type="button"
      onClick={onSelect}
      className={cn(
        "flex flex-col gap-2 rounded-md border p-3 text-left transition-[border-color,box-shadow,transform] duration-[var(--duration-fast)] hover:-translate-y-px",
        active ? "border-foreground ring-2 ring-ring ring-offset-2 ring-offset-paper" : "border-border hover:border-foreground/40",
      )}
    >
      <div
        className="flex h-8 w-full overflow-hidden rounded-sm border border-border"
        aria-hidden
      >
        <SkinPreviewStrip skin={skin} />
      </div>
      <span className="font-mono text-xs font-medium leading-tight">{t(`settings.skins.${skin}`)}</span>
    </button>
  );
}

function SkinPreviewStrip({ skin }: { skin: Skin }) {
  if (skin === "default") {
    return (
      <>
        <span className="flex-1 bg-[#18181b]" />
        <span className="flex-1 bg-[#e4e4e7]" />
        <span className="flex-1 bg-[#f4f4f5]" />
      </>
    );
  }

  const previews: Record<Exclude<Skin, "default">, [string, string, string]> = {
    dark: ["#fafafa", "#404040", "#0a0a0a"],
    nord: ["#88c0d0", "#4c566a", "#2e3440"],
    dracula: ["#bd93f9", "#6272a4", "#282a36"],
    catppuccin: ["#89b4fa", "#cba6f7", "#1e1e2e"],
    gruvbox: ["#fb4934", "#b8bb26", "#282828"],
    "tokyo-night": ["#7aa2f7", "#bb9af7", "#1a1b26"],
    "rose-pine": ["#c4a7e7", "#eb6f92", "#191724"],
    solarized: ["#268bd2", "#2aa198", "#002b36"],
    "one-dark": ["#61afef", "#c678dd", "#282c34"],
    "github-dark": ["#58a6ff", "#30363d", "#0d1117"],
    everforest: ["#a7c080", "#7fbbb3", "#2d353b"],
    kanagawa: ["#7e9cd8", "#957fb8", "#1f1f28"],
  };

  const [a, b, c] = previews[skin];
  return (
    <>
      <span className="flex-1" style={{ background: a }} />
      <span className="flex-1" style={{ background: b }} />
      <span className="flex-1" style={{ background: c }} />
    </>
  );
}

export function ThemeCard() {
  const { t } = useT();
  const skin = useThemeStore((s) => s.skin);
  const setSkin = useThemeStore((s) => s.setSkin);

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("settings.appearance")}</CardTitle>
        <CardDescription>{t("settings.appearanceDesc")}</CardDescription>
      </CardHeader>
      <CardContent>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 md:grid-cols-4">
          {SKINS.map((s) => (
            <SkinSwatch
              key={s.id}
              skin={s.id}
              active={skin === s.id}
              onSelect={() => void setSkin(s.id)}
            />
          ))}
        </div>
      </CardContent>
    </Card>
  );
}
